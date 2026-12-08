//! 数据库层：两个 SQLite 文件（核心库、模式库）、自动迁移、事务工具。
//!
//! 关键约定（decisions/032）：**一次业务动作只写一个库**。
//! 因此事务工具 `Db::in_tx` 只作用于一个库；要写两个库的需求应拆成两个动作，
//! 通知类跨库事件走各库内的 outbox（后续工单）。

pub mod migrations;

use crate::error::{ApiError, ErrorCode};
use rusqlite::{Connection, Transaction};
use std::path::Path;
use std::sync::Mutex;

/// 一个已打开并迁移完成的数据库。
pub struct Db {
    /// 库的名字，用于日志和错误说明（"core" 或 "mode"）
    name: &'static str,
    /// SQLite 连接。用互斥锁保证同一时刻只有一个使用者（骨架阶段够用）
    conn: Mutex<Connection>,
    /// 库文件里记录的版本号（user_version）
    file_version: i64,
    /// 本程序认识的最新版本号（迁移条数）
    known_version: i64,
}

impl Db {
    /// 打开（不存在则创建）并自动迁移。
    ///
    /// 若库文件版本比本程序更新：只警告，不迁移，并把库标为“受限”——
    /// 之后 `in_tx` 会拒绝写入（避免旧程序破坏新结构）。
    pub fn open(path: &Path, name: &'static str, migrations: &[&str]) -> Result<Db, ApiError> {
        let mut conn = Connection::open(path)
            .map_err(|e| ApiError::internal(format!("无法打开{name}库 {}：{e}", path.display())))?;
        // WAL 模式：读写互不阻塞
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(&mut conn, name, migrations).map(|(file_version, known_version)| Db {
            name,
            conn: Mutex::new(conn),
            file_version,
            known_version,
        })
    }

    /// 内存库，仅供测试。
    pub fn open_in_memory(name: &'static str, migrations: &[&str]) -> Result<Db, ApiError> {
        let mut conn = Connection::open_in_memory()?;
        let (file_version, known_version) = Self::init(&mut conn, name, migrations)?;
        Ok(Db {
            name,
            conn: Mutex::new(conn),
            file_version,
            known_version,
        })
    }

    /// 读取版本并执行尚未执行的迁移，返回（库版本，程序已知版本）。
    fn init(
        conn: &mut Connection,
        name: &'static str,
        migrations: &[&str],
    ) -> Result<(i64, i64), ApiError> {
        let known = migrations.len() as i64;
        let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if current > known {
            // 库比程序新：不动它，只警告
            eprintln!(
                "WARN 数据库 {name} 的版本（{current}）比本程序认识的（{known}）更新：已限制写入，请升级程序"
            );
            return Ok((current, known));
        }
        // 每条迁移与版本号更新放在同一个事务里：要么都成功，要么都不生效
        for (i, sql) in migrations.iter().enumerate().skip(current as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)
                .map_err(|e| ApiError::internal(format!("{name}库迁移 {} 失败：{e}", i + 1)))?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok((known, known))
    }

    /// 库名（"core" / "mode"）。
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// 库文件里的版本号。
    pub fn version(&self) -> i64 {
        self.file_version
    }

    /// 库是否比程序更新（此时禁止写入）。
    pub fn is_schema_ahead(&self) -> bool {
        self.file_version > self.known_version
    }

    /// 只读访问：不开事务，读完即还连接。
    pub fn read<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, rusqlite::Error>,
    ) -> Result<T, ApiError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ApiError::internal("数据库锁已损坏"))?;
        Ok(f(&conn)?)
    }

    /// 事务工具：**一次业务动作只写一个库**用它。
    ///
    /// 闭包返回 `Ok` 才提交；返回 `Err`（或中途 panic）一律回滚，
    /// 保证“中途失败时全部不生效”。库比程序新时直接拒绝。
    pub fn in_tx<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        if self.is_schema_ahead() {
            return Err(ApiError::new(
                ErrorCode::DbSchemaAhead,
                format!("{}库版本比程序新，已禁止写入，请升级程序", self.name),
            ));
        }
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ApiError::internal("数据库锁已损坏"))?;
        let tx = conn.transaction()?;
        // 闭包出错时 `tx` 被丢弃，rusqlite 会自动回滚
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: &[&str] = &["CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT);"];

    fn count(db: &Db) -> i64 {
        db.read(|c| c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0)))
            .unwrap()
    }

    #[test]
    fn 打开时自动迁移到最新版本() {
        let db = Db::open_in_memory("test", M).unwrap();
        assert_eq!(db.version(), 1);
        assert!(!db.is_schema_ahead());
    }

    #[test]
    fn 事务成功则提交() {
        let db = Db::open_in_memory("test", M).unwrap();
        db.in_tx(|tx| {
            tx.execute("INSERT INTO t (v) VALUES ('a')", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(count(&db), 1);
    }

    #[test]
    fn 事务中途失败则全部回滚() {
        let db = Db::open_in_memory("test", M).unwrap();
        let r: Result<(), ApiError> = db.in_tx(|tx| {
            tx.execute("INSERT INTO t (v) VALUES ('a')", [])?;
            tx.execute("INSERT INTO t (v) VALUES ('b')", [])?;
            // 模拟业务中途失败
            Err(ApiError::internal("故意失败"))
        });
        assert!(r.is_err());
        assert_eq!(count(&db), 0, "失败后一行都不该留下");
    }

    #[test]
    fn 迁移是增量的且只执行一次() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.db");
        let m2: &[&str] = &[M[0], "ALTER TABLE t ADD COLUMN w TEXT;"];
        assert_eq!(Db::open(&path, "t", M).unwrap().version(), 1);
        assert_eq!(Db::open(&path, "t", m2).unwrap().version(), 2);
        // 重复打开不再重复执行
        assert_eq!(Db::open(&path, "t", m2).unwrap().version(), 2);
    }

    #[test]
    fn 库比程序新时警告并拒绝写入但可读() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.db");
        let m2: &[&str] = &[M[0], "ALTER TABLE t ADD COLUMN w TEXT;"];
        Db::open(&path, "t", m2).unwrap(); // 用“新版本程序”建库
        let old = Db::open(&path, "t", M).unwrap(); // 再用“旧版本程序”打开
        assert!(old.is_schema_ahead());
        assert_eq!(old.version(), 2);
        let err = old.in_tx(|_| Ok(())).unwrap_err();
        assert_eq!(err.code, ErrorCode::DbSchemaAhead);
        assert_eq!(count(&old), 0, "读取仍应可用");
    }
}
