//! 数据库迁移清单。
//!
//! 规则：只追加、不修改已有条目。第 N 条迁移执行完后，库的 `user_version` 变为 N。
//! 并行开发时，各工单只在对应数组末尾“追加一条”，不要改前面的条目。

/// 核心库（DESIGN 里的“主库”：会话、消息、任务、决策记录等）的迁移。
pub const CORE_MIGRATIONS: &[&str] = &[
    // 1：元数据表。键值对，用来证明“前端 → 服务端 → 数据库”走通
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
     INSERT INTO meta (key, value) VALUES ('kind', 'core');",
    // 2：口令登录（工单 02）。只存口令哈希与会话令牌的哈希，绝不存明文
    "CREATE TABLE auth_credential (
         id INTEGER PRIMARY KEY CHECK (id = 1),  -- 只允许一行：整个桌面只有一个口令
         passphrase_hash TEXT NOT NULL,
         created_at INTEGER NOT NULL
     );
     CREATE TABLE auth_session (
         token_hash TEXT PRIMARY KEY,  -- 令牌的 SHA-256，不是令牌本身
         created_at INTEGER NOT NULL,
         expires_at INTEGER NOT NULL
     );
     -- 登录、拒绝等事件的留痕；detail 里不得出现口令或令牌
     CREATE TABLE auth_audit (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         at INTEGER NOT NULL,
         event TEXT NOT NULL,
         detail TEXT NOT NULL
     );",
    // 3：悬浮会话（工单 15）。会话与消息归主库（DESIGN“工程结构与数据”）。
    // 消息只存对话文字本身，不存任何业务数据；模型密钥绝不入库
    "CREATE TABLE chat_session (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         created_at INTEGER NOT NULL
     );
     CREATE TABLE chat_message (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         session_id INTEGER NOT NULL REFERENCES chat_session(id),
         role TEXT NOT NULL CHECK (role IN ('user','assistant')),
         content TEXT NOT NULL,
         created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_chat_message_session ON chat_message(session_id, id);",
    // 4：世界读取留痕（工单 03）。每次从只读通道读世界都记一行；
    // detail 里不得出现种子、运行编号或场景指纹（只记结果与世界分钟）
    "CREATE TABLE world_read_audit (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         at INTEGER NOT NULL,
         tool TEXT NOT NULL,
         ok INTEGER NOT NULL CHECK (ok IN (0,1)),
         world_minute INTEGER,
         detail TEXT NOT NULL
     );",
];

/// 模式库（业务模式的数据：批准、动作账本、案例状态等）的迁移。
pub const MODE_MIGRATIONS: &[&str] = &[
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
     INSERT INTO meta (key, value) VALUES ('kind', 'mode');",
    // 2：案例与判级留痕（工单 06）。案例状态归模式库，判级与建案同一事务写完（决策 032）。
    // 幂等键 dedup_key 唯一：同一事件只建一个案例（issue #7 确认稿 c）；
    // decision_log 每次判级记一行（CH-G3 可复盘），case_id 只在新建案例时有值。
    "CREATE TABLE cases (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         level INTEGER NOT NULL CHECK (level BETWEEN 0 AND 3),
         status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open')),
         source TEXT NOT NULL,
         event_kind TEXT NOT NULL,
         object TEXT NOT NULL,
         rule_id TEXT NOT NULL,
         reason TEXT NOT NULL,
         occurred_minute INTEGER NOT NULL,
         created_minute INTEGER NOT NULL,
         deadline_minute INTEGER NOT NULL,
         dedup_key TEXT NOT NULL UNIQUE
     );
     CREATE INDEX idx_cases_rank ON cases(status, level, deadline_minute);
     CREATE TABLE case_decision_log (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         at INTEGER NOT NULL,
         world_minute INTEGER NOT NULL,
         event_kind TEXT NOT NULL,
         object TEXT NOT NULL,
         rule_id TEXT NOT NULL,
         level INTEGER NOT NULL CHECK (level BETWEEN 0 AND 3),
         case_id INTEGER REFERENCES cases(id)
     );",
];
