//! 世界读取留痕：每次从只读通道读世界，都在核心库记一行（工单 03 验收：“每次读取留痕”）。
//!
//! 约定：`detail` 只写结果与说明，不得出现种子、运行编号、场景指纹。

use crate::db::Db;

/// 记一次读取。留痕失败只打印警告，不影响读数本身（与登录留痕一致）。
pub fn record_read(
    db: &Db,
    now: i64,
    tool: &str,
    ok: bool,
    world_minute: Option<u64>,
    detail: &str,
) {
    let r = db.in_tx(|tx| {
        tx.execute(
            "INSERT INTO world_read_audit (at, tool, ok, world_minute, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![now, tool, ok as i64, world_minute.map(|m| m as i64), detail],
        )?;
        Ok(())
    });
    if let Err(e) = r {
        eprintln!("WARN 世界读取留痕写入失败：{}", e.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::CORE_MIGRATIONS;

    #[test]
    fn 成功与失败的读取都留痕() {
        let d = Db::open_in_memory("core", CORE_MIGRATIONS).unwrap();
        record_read(&d, 100, "get_run", true, Some(60), "ok");
        record_read(&d, 101, "get_run", false, None, "通道关闭");
        let rows: Vec<(i64, Option<i64>)> = d
            .read(|c| {
                let mut st =
                    c.prepare("SELECT ok, world_minute FROM world_read_audit ORDER BY id")?;
                let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.collect::<Result<Vec<_>, _>>()
            })
            .unwrap();
        assert_eq!(rows, vec![(1, Some(60)), (0, None)]);
    }
}
