//! 会话与消息的存取（工单 15）。只存对话文字本身；模型密钥绝不入这里。

use crate::db::Db;
use crate::error::ApiError;
use rusqlite::OptionalExtension;
use serde::Serialize;

/// 一条消息。role 只有 user / assistant（迁移里的 CHECK 兜底）。
#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub created_at: i64,
}

/// 取常驻会话的 id；还没有就建一个（整个桌面先用一个常驻会话，M1 不做多个会话）。
pub fn ensure_session(db: &Db, now: i64) -> Result<i64, ApiError> {
    let existing: Option<i64> = db.read(|c| {
        c.query_row(
            "SELECT id FROM chat_session ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.into())
    })?;
    if let Some(id) = existing {
        return Ok(id);
    }
    db.in_tx(|tx| {
        // 并发兜底：写入前在事务里再查一次，避免建出两个会话
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM chat_session ORDER BY id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        tx.execute("INSERT INTO chat_session (created_at) VALUES (?1)", [now])?;
        Ok(tx.last_insert_rowid())
    })
}

/// 会话的全部消息，按时间先后。
pub fn list_messages(db: &Db, session_id: i64) -> Result<Vec<ChatMessage>, ApiError> {
    db.read(|c| {
        let mut stmt = c.prepare(
            "SELECT id, role, content, created_at
             FROM chat_message WHERE session_id = ?1 ORDER BY id",
        )?;
        let rows = stmt
            .query_map([session_id], |r| {
                Ok(ChatMessage {
                    id: r.get(0)?,
                    role: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// 插入一条消息，返回完整记录。
pub fn insert_message(
    db: &Db,
    session_id: i64,
    role: &str,
    content: &str,
    now: i64,
) -> Result<ChatMessage, ApiError> {
    db.in_tx(|tx| {
        tx.execute(
            "INSERT INTO chat_message (session_id, role, content, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![session_id, role, content, now],
        )?;
        let id = tx.last_insert_rowid();
        Ok(ChatMessage {
            id,
            role: role.to_string(),
            content: content.to_string(),
            created_at: now,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations;

    fn db() -> Db {
        Db::open_in_memory("core", migrations::CORE_MIGRATIONS).unwrap()
    }

    #[test]
    fn 没有会话时创建_有则复用() {
        let d = db();
        let a = ensure_session(&d, 100).unwrap();
        let b = ensure_session(&d, 200).unwrap();
        assert_eq!(a, b, "应复用同一个常驻会话");
    }

    #[test]
    fn 消息按先后返回() {
        let d = db();
        let s = ensure_session(&d, 100).unwrap();
        let m1 = insert_message(&d, s, "user", "你好", 101).unwrap();
        let _m2 = insert_message(&d, s, "assistant", "你好，需要什么？", 102).unwrap();
        let all = list_messages(&d, s).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, m1.id);
        assert_eq!(all[1].content, "你好，需要什么？");
        assert_eq!(all[1].role, "assistant");
    }
}
