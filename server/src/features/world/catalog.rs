//! 能力目录里与“世界时钟”有关的登记（连接器标准第 1、2、4、6 条，M1 手工登记 W-A）。
//!
//! 目录的作用：说清“能读什么、字段、更新频率、粒度、历史时长”，
//! 程序据此判断某个问题有没有数据可答，模型不能改写。
//! 这里只登记本工单新增的这一项读能力；后续工单各自追加自己的条目。

use serde_json::{json, Value};

/// 一项能力的登记内容。字段含义见连接器标准第 1 条。
pub struct Capability {
    /// 能力编号（全目录唯一）
    pub id: &'static str,
    /// 所属世界与类型：第 6 条，界面据此显示“仿真”
    pub world: &'static str,
    pub world_type: &'static str,
    /// 读还是写；第 2 条：这一项只走只读通道，Agent 拿不到写通道
    pub effect: &'static str,
    pub channel: &'static str,
    /// 对应的 MOM-MCP 工具
    pub tool: &'static str,
    /// 能读到的字段
    pub fields: &'static [&'static str],
    /// 更新频率、粒度、历史时长
    pub update_frequency: &'static str,
    pub granularity: &'static str,
    pub history: &'static str,
    /// 失败时统一转成的错误码；第 4 条
    pub error_code: &'static str,
}

/// W-A 世界时钟。
pub const WORLD_CLOCK: Capability = Capability {
    id: "world.clock",
    world: "W-A",
    world_type: "simulation",
    effect: "read",
    channel: "read-only",
    tool: "get_run",
    fields: &["clock", "scenario_id", "version"],
    update_frequency: "每次读取取当前值；时钟随宿主调度推进",
    granularity: "虚拟分钟",
    history: "只有当前值，不含历史",
    error_code: "E_WORLD_UNAVAILABLE",
};

/// 全部已登记的世界能力。
pub const ALL: &[&Capability] = &[&WORLD_CLOCK];

/// 转成接口回包用的 JSON。
pub fn to_json(c: &Capability) -> Value {
    json!({
        "id": c.id,
        "world": c.world,
        "world_type": c.world_type,
        "effect": c.effect,
        "channel": c.channel,
        "tool": c.tool,
        "fields": c.fields,
        "update_frequency": c.update_frequency,
        "granularity": c.granularity,
        "history": c.history,
        "error_code": c.error_code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn 每项能力都登记了连接器标准要求的内容() {
        for c in ALL {
            // 第 1 条：字段、频率、粒度、历史时长都不能空
            assert!(!c.fields.is_empty());
            assert!(!c.update_frequency.is_empty());
            assert!(!c.granularity.is_empty());
            assert!(!c.history.is_empty());
            // 第 2 条：世界能力只走只读通道
            assert_eq!((c.effect, c.channel), ("read", "read-only"));
            // 第 6 条：声明世界类型
            assert!(["simulation", "real"].contains(&c.world_type));
        }
    }

    #[test]
    fn 登记的错误码都在错误码表里() {
        // 第 4 条：错误统一转成 AgentDeck 错误码
        for c in ALL {
            assert!(
                ErrorCode::ALL.iter().any(|e| e.as_str() == c.error_code),
                "{} 未登记",
                c.error_code
            );
        }
    }
}
