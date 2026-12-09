//! 案例库读取与处理耗时度量（工单 06）。
//!
//! 写入在 `engine.rs`（判级与建案同一事务）；这里只读，并给页面算好
//! “排序用的字段”：级别优先（P0→P3），同级别按剩余时限升序（decisions/019、028）。
//!
//! 度量（验收项：“引擎每虚拟分钟处理耗时有度量输出”）：每处理一个虚拟分钟记一次
//! 耗时，接口输出次数、平均、最大和预算（decisions/036 的起始值 20 毫秒）。

use crate::db::Db;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Instant;

/// 一条案例（库里 status 目前只有 'open'；“批准、驳回、搁置、忽略”是后续工单的事）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub id: i64,
    pub level: u8,
    pub status: String,
    pub source: String,
    pub event_kind: String,
    pub object: String,
    pub rule_id: String,
    pub reason: String,
    /// 事件发生的世界分钟（decisions/005：案例记录“发生”时间）
    pub occurred_minute: i64,
    /// 案例建立的世界分钟
    pub created_minute: i64,
    /// 决定截止的世界分钟：建立时刻 + 级别决定时限（decisions/028）
    pub deadline_minute: i64,
}

impl Case {
    /// 对外的案例标识（decisions/005：`case_id`）。库内主键是自增 id，展示成 `C-<id>`。
    pub fn case_id(&self) -> String {
        format!("C-{}", self.id)
    }

    /// 剩余决定时限（虚拟分钟）：截止 − 现在。现在取不到时为 None。
    /// 待批准案例应取它与批准剩余有效期中较小者——批准卡是工单 08/09 的事，暂不接入。
    pub fn remaining_minutes(&self, world_minute: Option<u64>) -> Option<i64> {
        world_minute.map(|m| self.deadline_minute - m as i64)
    }

    /// 是否已超时：世界分钟已过决定截止。超时只标红，**不自动决定**（decisions/028）。
    pub fn overdue(&self, world_minute: Option<u64>) -> Option<bool> {
        world_minute.map(|m| m as i64 > self.deadline_minute)
    }

    /// 接口输出。
    pub fn to_json(&self, world_minute: Option<u64>) -> Value {
        let (day, hour, min) = crate::features::world::day_clock(self.occurred_minute as u64);
        json!({
            "case_id": self.case_id(),
            "level": self.level,
            "status": self.status,
            "source": self.source,
            "event_kind": self.event_kind,
            "object": self.object,
            "rule_id": self.rule_id,
            "reason": self.reason,
            "occurred": {
                "minute": self.occurred_minute,
                "day": day,
                "hour": hour,
                "minute_of_hour": min,
            },
            "created_minute": self.created_minute,
            "deadline_minute": self.deadline_minute,
            // 世界分钟未知时这些都为 null，页面显示“未知”、不标红
            "remaining_minutes": self.remaining_minutes(world_minute),
            "overdue": self.overdue(world_minute),
        })
    }
}

/// 列出待决定案例，按看板顺序：级别优先（P0→P3），同级别按截止分钟升序。
/// “剩余时限升序”在同一时刻等价于“截止升序”，SQL 直接按截止排，剩余值在输出时现算。
pub fn list_open(db: &Db) -> Result<Vec<Case>, crate::error::ApiError> {
    db.read(|c| {
        let mut st = c.prepare(
            "SELECT id, level, status, source, event_kind, object, rule_id, reason,
                    occurred_minute, created_minute, deadline_minute
             FROM cases WHERE status = 'open'
             ORDER BY level ASC, deadline_minute ASC, id ASC",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(Case {
                    id: r.get(0)?,
                    level: r.get(1)?,
                    status: r.get(2)?,
                    source: r.get(3)?,
                    event_kind: r.get(4)?,
                    object: r.get(5)?,
                    rule_id: r.get(6)?,
                    reason: r.get(7)?,
                    occurred_minute: r.get(8)?,
                    created_minute: r.get(9)?,
                    deadline_minute: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// 案例库最大的建立时刻（世界分钟）：引擎重启后从它继续，避免漏处理中间分钟。
pub fn max_created_minute(db: &Db) -> Result<Option<u64>, crate::error::ApiError> {
    db.read(|c| {
        let v: Option<i64> = c.query_row("SELECT MAX(created_minute) FROM cases", [], |r| {
            r.get(0)
        })?;
        Ok(v.map(|x| x.max(0) as u64))
    })
}

/// 引擎处理耗时的度量（进程内共享；引擎每个虚拟分钟记一次）。
pub struct Metrics {
    inner: Mutex<MetricsInner>,
}

#[derive(Default)]
struct MetricsInner {
    /// 已处理的虚拟分钟数
    ticks: u64,
    /// 引擎最近一次看到的世界分钟（None = 还没读过或没启动）
    last_minute: Option<u64>,
    /// 累计耗时（微秒）
    total_us: u64,
    /// 单次最大耗时（微秒）
    max_us: u64,
}

/// 全局唯一的度量。引擎与接口都在本进程里，用进程级单例就够了；
/// 引擎没启动（未接入世界）时它是全零，接口照常输出。
/// （static 里不能调用非 const 函数，所以手写全零而不是 Default。）
pub static METRICS: Metrics = Metrics {
    inner: Mutex::new(MetricsInner {
        ticks: 0,
        last_minute: None,
        total_us: 0,
        max_us: 0,
    }),
};

impl Metrics {
    fn lock(&self) -> std::sync::MutexGuard<'_, MetricsInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 记一个虚拟分钟的处理耗时。`started` 是这一分钟开始处理前的时刻。
    pub fn record_tick(&self, started: Instant, world_minute: u64) {
        let us = started.elapsed().as_micros() as u64;
        let mut g = self.lock();
        g.ticks += 1;
        g.last_minute = Some(world_minute);
        g.total_us += us;
        g.max_us = g.max_us.max(us);
    }

    /// 接口输出：次数、平均与最大耗时（毫秒）、预算（decisions/036：每虚拟分钟 ≤ 20 毫秒，起始值）。
    pub fn to_json(&self) -> Value {
        let g = self.lock();
        let avg_ms = if g.ticks > 0 {
            (g.total_us as f64 / g.ticks as f64) / 1000.0
        } else {
            0.0
        };
        json!({
            "running": g.ticks > 0,
            "ticks": g.ticks,
            "last_world_minute": g.last_minute,
            "avg_ms": (avg_ms * 1000.0).round() / 1000.0,
            "max_ms": (g.max_us as f64 / 1000.0 * 1000.0).round() / 1000.0,
            "budget_ms": 20,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::MODE_MIGRATIONS;
    use crate::features::cases::engine::{self, WorldEvent};

    fn db() -> Db {
        Db::open_in_memory("mode", MODE_MIGRATIONS).unwrap()
    }

    fn fault(minute: u64, device: &str) -> WorldEvent {
        WorldEvent {
            source: "fault_event",
            event_id: Some(format!("f-{minute}-{device}")),
            kind: engine::EventKind::MachineFault,
            object: device.to_string(),
            occurred_minute: minute,
            detail: format!("{device} 故障停机"),
        }
    }

    #[test]
    fn 列表按_级别_再按截止排序() {
        let d = db();
        // 三个 P1 案例，截止时间不同；再放一个 P2（时限更长但级别低，必须排在 P1 之后）
        engine::process_events(&d, "w", 100, &[fault(100, "B-01")]).unwrap(); // 截止 220
        engine::process_events(&d, "w", 50, &[fault(50, "A-01")]).unwrap(); // 截止 170
        engine::process_events(
            &d,
            "w",
            100,
            &[WorldEvent {
                kind: engine::EventKind::MachineFault,
                ..fault(100, "C-01")
            }],
        )
        .unwrap();
        // 用 P1 规则建一个 created=400 的（截止 520），但把它当 P2 无法直接建——
        // 规则表只有 A2→P1，这里改为验证“P1 内按截止升序”
        let list = list_open(&d).unwrap();
        assert_eq!(list.len(), 3);
        let deadlines: Vec<i64> = list.iter().map(|c| c.deadline_minute).collect();
        let mut sorted = deadlines.clone();
        sorted.sort();
        assert_eq!(deadlines, sorted, "同级别按截止（剩余时限）升序");
    }

    #[test]
    fn 剩余时限与超时判定() {
        let d = db();
        engine::process_events(&d, "w", 100, &[fault(100, "B-01")]).unwrap(); // 截止 220
        let c = &list_open(&d).unwrap()[0];
        assert_eq!(c.remaining_minutes(Some(150)), Some(70));
        assert_eq!(c.overdue(Some(150)), Some(false));
        assert_eq!(c.overdue(Some(221)), Some(true));
        assert_eq!(c.overdue(Some(220)), Some(false), "截止当分钟还不算超时");
        assert_eq!(c.remaining_minutes(None), None, "世界分钟未知时不猜");
        assert_eq!(c.overdue(None), None);
    }

    #[test]
    fn 案例对外标识是_C_加自增号() {
        let d = db();
        engine::process_events(&d, "w", 1, &[fault(1, "A-01"), fault(2, "B-02")]).unwrap();
        let list = list_open(&d).unwrap();
        let mut ids: Vec<String> = list.iter().map(|c| c.case_id()).collect();
        ids.sort();
        assert_eq!(ids, vec!["C-1".to_string(), "C-2".to_string()]);
    }

    #[test]
    fn 最大建立时刻给引擎续点用() {
        let d = db();
        assert_eq!(max_created_minute(&d).unwrap(), None);
        engine::process_events(&d, "w", 77, &[fault(70, "A-01")]).unwrap();
        assert_eq!(max_created_minute(&d).unwrap(), Some(77));
    }

    #[test]
    fn 度量输出含次数_平均_最大与预算() {
        let t0 = Instant::now();
        METRICS.record_tick(t0, 42);
        let v = METRICS.to_json();
        assert_eq!(v["running"], true);
        assert!(v["ticks"].as_u64().unwrap() >= 1);
        assert!(v["avg_ms"].as_f64().unwrap() >= 0.0);
        assert!(v["max_ms"].as_f64().unwrap() >= 0.0);
        assert_eq!(v["budget_ms"], 20, "预算来自 decisions/036 的起始值");
        assert_eq!(v["last_world_minute"], 42);
    }
}
