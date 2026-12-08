//! 登录相关的数据库读写（核心库）。每个动作只写一个库（decisions/032）。

use crate::db::Db;
use crate::error::{ApiError, ErrorCode};
use rusqlite::{params, OptionalExtension};

/// 取已存的口令哈希；还没设置口令时为 None。
pub fn stored_hash(db: &Db) -> Result<Option<String>, ApiError> {
    db.read(|c| {
        c.query_row(
            "SELECT passphrase_hash FROM auth_credential WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()
    })
}

/// 首次设置口令并同时建立会话（同一个事务）。口令已存在则失败，不覆盖。
pub fn setup(db: &Db, hash: &str, token_hash: &str, now: i64, ttl: i64) -> Result<(), ApiError> {
    db.in_tx(|tx| {
        // INSERT OR IGNORE + 检查影响行数：并发的第二次设置会得到 0 行，从而被拒绝
        let n = tx.execute(
            "INSERT OR IGNORE INTO auth_credential (id, passphrase_hash, created_at) VALUES (1, ?1, ?2)",
            params![hash, now],
        )?;
        if n == 0 {
            return Err(ApiError::new(ErrorCode::AuthAlreadySet, "口令已设置，不能重复设置"));
        }
        tx.execute(
            "INSERT INTO auth_session (token_hash, created_at, expires_at) VALUES (?1, ?2, ?3)",
            params![token_hash, now, now + ttl],
        )?;
        insert_audit(tx, now, "setup", "首次设置口令")?;
        Ok(())
    })
}

/// 登录成功：清理过期会话并建立新会话。
pub fn create_session(db: &Db, token_hash: &str, now: i64, ttl: i64) -> Result<(), ApiError> {
    db.in_tx(|tx| {
        tx.execute(
            "DELETE FROM auth_session WHERE expires_at <= ?1",
            params![now],
        )?;
        tx.execute(
            "INSERT INTO auth_session (token_hash, created_at, expires_at) VALUES (?1, ?2, ?3)",
            params![token_hash, now, now + ttl],
        )?;
        insert_audit(tx, now, "login_ok", "登录成功")?;
        Ok(())
    })
}

/// 该令牌哈希对应的会话是否存在且未过期。
pub fn session_valid(db: &Db, token_hash: &str, now: i64) -> Result<bool, ApiError> {
    db.read(|c| {
        c.query_row(
            "SELECT 1 FROM auth_session WHERE token_hash = ?1 AND expires_at > ?2",
            params![token_hash, now],
            |_| Ok(()),
        )
        .optional()
        .map(|o| o.is_some())
    })
}

/// 删除会话（退出登录）。
pub fn delete_session(db: &Db, token_hash: &str, now: i64) -> Result<(), ApiError> {
    db.in_tx(|tx| {
        tx.execute(
            "DELETE FROM auth_session WHERE token_hash = ?1",
            params![token_hash],
        )?;
        insert_audit(tx, now, "logout", "退出登录")?;
        Ok(())
    })
}

/// 留痕。`detail` 只写事件说明，不得包含口令或令牌。
/// 留痕失败不应改变主流程的结果，所以调用方用 `audit` 并忽略错误。
fn insert_audit(
    tx: &rusqlite::Transaction,
    now: i64,
    event: &str,
    detail: &str,
) -> Result<(), rusqlite::Error> {
    tx.execute(
        "INSERT INTO auth_audit (at, event, detail) VALUES (?1, ?2, ?3)",
        params![now, event, detail],
    )?;
    Ok(())
}

/// 单独写一条留痕（用于“被拒绝”这类没有其他写入的场合）。
pub fn audit(db: &Db, now: i64, event: &str, detail: &str) {
    if let Err(e) = db.in_tx(|tx| Ok(insert_audit(tx, now, event, detail)?)) {
        // 只打印错误说明，不含敏感信息
        eprintln!("WARN 留痕写入失败：{}", e.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::CORE_MIGRATIONS;

    fn db() -> Db {
        Db::open_in_memory("core", CORE_MIGRATIONS).unwrap()
    }

    #[test]
    fn 口令只能设置一次() {
        let d = db();
        setup(&d, "h1", "t1", 100, 10).unwrap();
        let err = setup(&d, "h2", "t2", 101, 10).unwrap_err();
        assert_eq!(err.code, ErrorCode::AuthAlreadySet);
        assert_eq!(
            stored_hash(&d).unwrap().as_deref(),
            Some("h1"),
            "不得被覆盖"
        );
        assert!(
            !session_valid(&d, "t2", 101).unwrap(),
            "失败的设置不得留下会话"
        );
    }

    #[test]
    fn 会话过期后无效() {
        let d = db();
        setup(&d, "h", "t", 100, 10).unwrap();
        assert!(session_valid(&d, "t", 109).unwrap());
        assert!(!session_valid(&d, "t", 110).unwrap());
    }

    #[test]
    fn 退出登录后会话失效() {
        let d = db();
        setup(&d, "h", "t", 100, 10).unwrap();
        delete_session(&d, "t", 101).unwrap();
        assert!(!session_valid(&d, "t", 102).unwrap());
    }
}
