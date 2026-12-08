//! 数据库迁移清单。
//!
//! 规则：只追加、不修改已有条目。第 N 条迁移执行完后，库的 `user_version` 变为 N。
//! 并行开发时，各工单只在对应数组末尾“追加一条”，不要改前面的条目。

/// 核心库（DESIGN 里的“主库”：会话、消息、任务、决策记录等）的迁移。
pub const CORE_MIGRATIONS: &[&str] = &[
    // 1：元数据表。键值对，用来证明“前端 → 服务端 → 数据库”走通
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
     INSERT INTO meta (key, value) VALUES ('kind', 'core');",
];

/// 模式库（业务模式的数据：批准、动作账本、案例状态等）的迁移。
pub const MODE_MIGRATIONS: &[&str] = &[
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
     INSERT INTO meta (key, value) VALUES ('kind', 'mode');",
];
