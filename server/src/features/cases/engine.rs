//! 事件分级引擎（工单 06）。
//!
//! 职责（MOM_DESK“案例分级与决定时限”、issue #7 已确认的分级规则表草案）：
//! - **判级只由这里的固定代码执行**（CH-P1：模型负责理解，程序负责决定），
//!   模型不能降级；每次判级把命中的规则编号写入 `case_decision_log`（CH-G3，可复盘）。
//! - **同一事件只建一个案例**：靠幂等键的 UNIQUE 约束（确认稿：世界类型 + 事件源 +
//!   事件唯一 ID；来源不给唯一 ID 时退化用 世界 + 对象 + 事件类型 + 世界时钟分钟）。
//! - 决定时限按级别查表（decisions/028 的示例值，可配置、未校准）：
//!   案例建立时刻 + 时限 = 决定截止的世界分钟，超时由页面标红、不自动决定。

use crate::db::Db;

/// 事件类型（世界来源产生的原始记录的类型）。后续工单按需追加
/// （A1 部件预警、B1 缺料、C1 首件不合格、D1 急单），已确认规则表会随之扩行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// A2：机床故障停机（MOM-MCP R3 的偶发故障；R3 交付前由 Mock 事件源顶替）
    MachineFault,
}

impl EventKind {
    /// 对外（API、契约、日志）的稳定标识。
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::MachineFault => "machine_fault",
        }
    }

    /// 从标识反解；未知标识返回 None（不猜、不建案）。
    pub fn from_str(s: &str) -> Option<EventKind> {
        match s {
            "machine_fault" => Some(EventKind::MachineFault),
            _ => None,
        }
    }
}

/// 案例级别 P0～P3（decisions/005：级别只表示严重度）。
/// 数值即排序权重：P0 最先。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    P0 = 0,
    P1 = 1,
    P2 = 2,
    P3 = 3,
}

impl Level {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// 决定时限（虚拟分钟）。decisions/028 的示例值：P0 30 / P1 120 / P2 480 / P3 1440。
    /// 按级别可配置、未校准，上线前须按工厂实际调整；配置化留给后续工单。
    pub fn deadline_minutes(self) -> u64 {
        match self {
            Level::P0 => 30,
            Level::P1 => 120,
            Level::P2 => 480,
            Level::P3 => 1440,
        }
    }

    pub fn from_u8(v: u8) -> Option<Level> {
        match v {
            0 => Some(Level::P0),
            1 => Some(Level::P1),
            2 => Some(Level::P2),
            3 => Some(Level::P3),
            _ => None,
        }
    }
}

/// 一条分级规则（已确认规则表的一行）。
pub struct Rule {
    /// 规则编号：写进 `case_decision_log`，复盘时能对回规则表
    pub id: &'static str,
    /// 适用的世界事件类型
    pub kind: EventKind,
    /// 判出的级别
    pub level: Level,
    /// 一句话依据（给人看，也进日志）
    pub why: &'static str,
}

/// 规则表：只覆盖 M1 必做场景（issue #7 确认稿）。其余场景随各自工单扩行。
/// A2 机床故障统一判 P1（不区分瓶颈/非瓶颈：世界暂无设备关键度属性，
/// 按“等级不明取更高”的保守原则）。P0 不设触发条件（M1 判不了）。
pub const RULES: &[Rule] = &[Rule {
    id: "A2-FAULT-P1",
    kind: EventKind::MachineFault,
    level: Level::P1,
    why: "机床故障停机，M1 统一判 P1（issue #7 确认稿 a）",
}];

/// 一个世界事件：来源产生的原始记录（decisions/005 术语）。
#[derive(Debug, Clone)]
pub struct WorldEvent {
    /// 事件源标识（幂等键的一部分，如 "fault_event"）
    pub source: &'static str,
    /// 事件唯一 ID；来源给不出时为 None（退化幂等键）。R3 交付时核实是否携带。
    pub event_id: Option<String>,
    pub kind: EventKind,
    /// 对象：事件发生在什么上（设备编号等）
    pub object: String,
    /// 发生时刻（世界分钟）
    pub occurred_minute: u64,
    /// 人能读懂的说明（进案例的 reason）
    pub detail: String,
}

/// 判级：查规则表；命中多条取最高级（风险只能由规则升高，确认稿通用规则 2）。
/// 返回 (规则编号, 级别)；没有任何规则命中时返回 None——不是所有事件都要建案。
pub fn classify(kind: EventKind) -> Option<(&'static str, Level, &'static str)> {
    let mut best: Option<(&Rule, Level)> = None;
    for r in RULES {
        if r.kind == kind {
            let better = match &best {
                None => true,
                Some((_, lvl)) => r.level > *lvl,
            };
            if better {
                best = Some((r, r.level));
            }
        }
    }
    best.map(|(r, lvl)| (r.id, lvl, r.why))
}

/// 幂等键（确认稿 c）：
/// - 事件带唯一 ID：`<世界类型>:<事件源>:<事件唯一 ID>`
/// - 不带：退化键 `<世界类型>:<对象>:<事件类型>:<世界时钟分钟>`
///
/// 已知取舍（issue #7 确认时 bot-0 提示）：退化键含“世界时钟分钟”，同一设备同一类
/// 事件在同一虚拟分钟内发生两次会被合并成一个案例；M1 场景影响很小，已记录。
pub fn dedup_key(world: &str, e: &WorldEvent) -> String {
    match &e.event_id {
        Some(id) => format!("{}:{}:{}", world, e.source, id),
        None => format!(
            "{}:{}:{}:{}",
            world,
            e.object,
            e.kind.as_str(),
            e.occurred_minute
        ),
    }
}

/// 一批事件的处理结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// 收到的事件数
    pub seen: usize,
    /// 有规则命中、做了判级的事件数
    pub judged: usize,
    /// 实际新建的案例数（幂等重放不重复计）
    pub created: usize,
}

/// 处理一批世界事件：判级 → 建案（幂等）→ 写判级日志。
/// 判级与建案都在模式库的同一个事务里（decisions/032：一次业务动作只写一个库）。
/// `world_minute` 是“现在”的世界分钟：案例建立时刻取它，决定截止 = 它 + 级别时限。
pub fn process_events(
    db: &Db,
    world: &str,
    world_minute: u64,
    events: &[WorldEvent],
) -> Result<Summary, crate::error::ApiError> {
    let mut summary = Summary { seen: events.len(), ..Default::default() };
    db.in_tx(|tx| {
        for e in events {
            let Some((rule_id, level, _why)) = classify(e.kind) else {
                continue; // 没有规则命中：不判级、不建案
            };
            summary.judged += 1;
            let key = dedup_key(world, e);
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO cases
                     (level, status, source, event_kind, object, rule_id, reason,
                      occurred_minute, created_minute, deadline_minute, dedup_key)
                 VALUES (?1, 'open', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                rusqlite::params![
                    level.as_u8(),
                    e.source,
                    e.kind.as_str(),
                    e.object,
                    rule_id,
                    e.detail,
                    e.occurred_minute as i64,
                    world_minute as i64,
                    (world_minute + level.deadline_minutes()) as i64,
                    key,
                ],
            )?;
            // 幂等键已存在（inserted == 0）时不新建；判级本身仍记日志
            let case_id: Option<i64> = if inserted > 0 {
                summary.created += 1;
                Some(tx.last_insert_rowid())
            } else {
                None
            };
            tx.execute(
                "INSERT INTO case_decision_log
                     (at, world_minute, event_kind, object, rule_id, level, case_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    crate::features::auth::session::now(),
                    world_minute as i64,
                    e.kind.as_str(),
                    e.object,
                    rule_id,
                    level.as_u8(),
                    case_id,
                ],
            )?;
        }
        Ok(())
    })?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::MODE_MIGRATIONS;

    fn db() -> Db {
        Db::open_in_memory("mode", MODE_MIGRATIONS).unwrap()
    }

    fn fault(minute: u64, device: &str) -> WorldEvent {
        WorldEvent {
            source: "fault_event",
            event_id: Some(format!("f-{minute}-{device}")),
            kind: EventKind::MachineFault,
            object: device.to_string(),
            occurred_minute: minute,
            detail: format!("{device} 故障停机"),
        }
    }

    #[test]
    fn a2_机床故障判_p1() {
        let (rule, level, _why) = classify(EventKind::MachineFault).unwrap();
        assert_eq!(rule, "A2-FAULT-P1");
        assert_eq!(level, Level::P1);
    }

    #[test]
    fn p1_决定时限是_120_虚拟分钟() {
        assert_eq!(Level::P1.deadline_minutes(), 120);
        assert_eq!(Level::P0.deadline_minutes(), 30);
        assert_eq!(Level::P2.deadline_minutes(), 480);
        assert_eq!(Level::P3.deadline_minutes(), 1440);
    }

    #[test]
    fn 幂等键_带唯一_id_用三元组_不带用退化键() {
        let with_id = fault(10, "VMC-01");
        assert_eq!(dedup_key("wa-cnc", &with_id), "wa-cnc:fault_event:f-10-VMC-01");
        let no_id = WorldEvent { event_id: None, ..with_id };
        assert_eq!(dedup_key("wa-cnc", &no_id), "wa-cnc:VMC-01:machine_fault:10");
    }

    #[test]
    fn 同一事件只建一个案例_重放不重复() {
        let d = db();
        let s1 = process_events(&d, "wa-cnc", 10, &[fault(10, "VMC-01")]).unwrap();
        assert_eq!(s1, Summary { seen: 1, judged: 1, created: 1 });
        // 同一事件再来一次：判级仍发生（日志仍记），但不新建案例
        let s2 = process_events(&d, "wa-cnc", 11, &[fault(10, "VMC-01")]).unwrap();
        assert_eq!(s2, Summary { seen: 1, judged: 1, created: 0 });
        let n: i64 = d
            .read(|c| c.query_row("SELECT COUNT(*) FROM cases", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(n, 1, "同一事件只建一个案例");
    }

    #[test]
    fn 退化键路径_同一对象同一分钟只建一个案例() {
        let d = db();
        let mut e1 = fault(10, "VMC-01");
        e1.event_id = None;
        let mut e2 = fault(10, "VMC-01");
        e2.event_id = None;
        process_events(&d, "wa-cnc", 10, &[e1, e2]).unwrap();
        let n: i64 = d
            .read(|c| c.query_row("SELECT COUNT(*) FROM cases", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(n, 1, "退化键：世界+对象+类型+分钟相同只建一个");
    }

    #[test]
    fn 判级每次都写日志_新建的案例号也记下() {
        let d = db();
        process_events(&d, "wa-cnc", 10, &[fault(10, "VMC-01")]).unwrap();
        process_events(&d, "wa-cnc", 11, &[fault(10, "VMC-01")]).unwrap();
        let rows: Vec<(String, i64, Option<i64>)> = d
            .read(|c| {
                let mut st = c.prepare(
                    "SELECT rule_id, level, case_id FROM case_decision_log ORDER BY id",
                )?;
                let rows = st
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .unwrap();
        assert_eq!(rows.len(), 2, "每次判级都留痕");
        assert_eq!(rows[0].0, "A2-FAULT-P1");
        assert_eq!(rows[0].1, 1, "P1 = 1");
        assert!(rows[0].2.is_some(), "首次判级新建了案例");
        assert_eq!(rows[1].2, None, "重放判级不新建案例");
    }

    #[test]
    fn 决定截止_等于_建立时刻加级别时限() {
        let d = db();
        process_events(&d, "wa-cnc", 100, &[fault(100, "VMC-01")]).unwrap();
        let deadline: i64 = d
            .read(|c| c.query_row("SELECT deadline_minute FROM cases", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(deadline, 220, "P1（120 分钟）：100 + 120 = 220");
    }

    #[test]
    fn 未知的事件类型不判级不建案() {
        // 来源给了不认识的类型标识就解不出来：不猜、不建案
        assert_eq!(EventKind::from_str("unknown_kind"), None);
        assert_eq!(EventKind::from_str("machine_fault"), Some(EventKind::MachineFault));
    }
}
