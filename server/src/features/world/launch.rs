//! 启动编排：按 MOM-MCP #254 记载的调用顺序，把 W-A 仿真世界准备好，
//! 并把站点与唯一运行绑定到一条只读连接（决策 047、049）。
//!
//! 顺序（受信通道 = 能写的那条，只在本文件里短暂使用，用完即关）：
//! 1. 站点设置：创建草稿 → 预览 → 激活（W-A 需要 6 个工位的设置，否则打不开场景）。
//! 2. 受信通道：`open_scenario` 打开 `wa-cnc` 基础运行，再用 `open_from_base` 带种子得到独立运行。
//! 3. 指纹核对：拿受信回执里的场景指纹与期望值比较（只读通道不返回指纹）。
//!    一致才记“已对齐”；不一致则**停在发布之前**；缺失记“指纹缺失”，不记已对齐。
//! 4. 只读通道：启动带 `--world-read-run <运行>` 的只读连接，之后页面只经它读世界。
//!
//! 种子只经受信通道传递，不写日志、不进接口回包、不进数据库。

use super::mcp::McpClient;
use super::{Alignment, WorldState};
use crate::error::{ApiError, ErrorCode};
use crate::features::control::Controller;
use serde_json::json;
use std::path::{Path, PathBuf};

/// 场景固定为 W-A 的默认场景（24 台机床）。
const SCENARIO_ID: &str = "wa-cnc";
const SCENARIO_VERSION: u64 = 1;
/// W-A 必须有设置的 6 个工位（MOM-MCP `docs/WA_HOST_STARTUP.md`）。
const WORK_CENTERS: [&str; 6] = ["WA-VMC", "WA-HMC", "WA-TURN", "WA-5AX", "WA-ASM", "WA-QA"];

/// 启动配置，全部来自环境变量（见 `from_env`）。
#[derive(Debug, Clone)]
pub struct WorldConfig {
    /// MOM-MCP 可执行文件路径
    pub mom_bin: PathBuf,
    /// 生产站点标识
    pub site: String,
    /// 仿真种子（由宿主持有，不对外）
    pub seed: u64,
    /// 期望的场景指纹；没配置则无法核对，只记“未核对”
    pub expected_fingerprint: Option<String>,
    /// 调速比例：宿主自己调度配置里的值（每秒推进的虚拟分钟数）；没配置为 None，页面显示“未知”
    pub sim_speed: Option<f64>,
}

impl WorldConfig {
    /// 读环境变量。没设置 `AGENTDECK_MOM_BIN` 表示不接入仿真世界（返回 `None`）；
    /// 设置了但缺种子或值不合法，返回带明确原因的错误。
    ///
    /// - `AGENTDECK_MOM_BIN`：MOM-MCP 可执行文件
    /// - `AGENTDECK_WORLD_SEED`：仿真种子（非负整数，必填）
    /// - `AGENTDECK_WORLD_SITE`：站点，默认 `SITE-A`
    /// - `AGENTDECK_EXPECTED_FINGERPRINT`：期望的场景指纹（可选）
    /// - `AGENTDECK_SIM_SPEED`：调速比例（可选，正数）
    pub fn from_env() -> Result<Option<WorldConfig>, ApiError> {
        let Some(bin) = std::env::var_os("AGENTDECK_MOM_BIN") else {
            return Ok(None);
        };
        let bad = |m: &str| ApiError::new(ErrorCode::BadRequest, m.to_string());
        let seed = std::env::var("AGENTDECK_WORLD_SEED")
            .map_err(|_| {
                bad("已设置 AGENTDECK_MOM_BIN，还须设置 AGENTDECK_WORLD_SEED（仿真种子）")
            })?
            .parse::<u64>()
            .map_err(|_| bad("AGENTDECK_WORLD_SEED 须是非负整数"))?;
        let sim_speed = match std::env::var("AGENTDECK_SIM_SPEED") {
            Ok(v) => Some(
                v.parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x > 0.0)
                    .ok_or_else(|| bad("AGENTDECK_SIM_SPEED 须是正数"))?,
            ),
            Err(_) => None,
        };
        Ok(Some(WorldConfig {
            mom_bin: PathBuf::from(bin),
            site: std::env::var("AGENTDECK_WORLD_SITE").unwrap_or_else(|_| "SITE-A".into()),
            seed,
            expected_fingerprint: std::env::var("AGENTDECK_EXPECTED_FINGERPRINT")
                .ok()
                .filter(|s| !s.is_empty()),
            sim_speed,
        }))
    }
}

/// 指纹脱敏：只留前缀和摘要的前 12 位，足够对比，不够还原。
pub fn mask_fingerprint(fp: &str) -> String {
    match fp.rsplit_once(':') {
        Some((prefix, digest)) => {
            let head: String = digest.chars().take(12).collect();
            format!("{prefix}:{head}…")
        }
        None => fp.chars().take(12).collect::<String>() + "…",
    }
}

/// 比对结果：Ok 为可以发布的对齐状态，Err 为不一致时的脱敏说明。
pub fn compare_fingerprint(
    expected: Option<&str>,
    actual: Option<&str>,
) -> Result<Alignment, String> {
    match (expected, actual) {
        // 实际指纹缺失：无论有无期望值，都只记“指纹缺失”，不算已对齐
        (_, None) => Ok(Alignment::FingerprintMissing),
        // 没有期望值可比：诚实地记“未核对”
        (None, Some(_)) => Ok(Alignment::NotChecked),
        (Some(e), Some(a)) if e == a => Ok(Alignment::Aligned),
        (Some(e), Some(a)) => Err(format!(
            "场景指纹不一致：期望 {}，实际 {}",
            mask_fingerprint(e),
            mask_fingerprint(a)
        )),
    }
}

fn unavailable(msg: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::WorldUnavailable, msg.into())
}

/// 受信通道的公共参数：同一份运行库与设置库。
fn common_args(site: &str, run_db: &Path, settings_db: &Path) -> Vec<String> {
    vec![
        "--db".into(),
        run_db.display().to_string(),
        "--production-site".into(),
        site.into(),
        "--production-settings-db".into(),
        settings_db.display().to_string(),
    ]
}

/// 第 1 步：在设置库里激活 W-A 所需的 6 个工位设置。
async fn publish_site_settings(cfg: &WorldConfig, settings_db: &Path) -> Result<(), String> {
    let args: Vec<String> = [
        "settings-stdio",
        "--site",
        &cfg.site,
        "--draft-tools",
        "--activation-actor",
        "planner",
        "--db",
        &settings_db.display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut editor = McpClient::spawn(&cfg.mom_bin, &args).await?;
    let centers: Vec<_> = WORK_CENTERS
        .iter()
        .map(|c| json!({"work_center": c, "active": true}))
        .collect();
    let shifts: Vec<_> = WORK_CENTERS
        .iter()
        .enumerate()
        .map(|(i, c)| {
            json!({"shift_id": format!("SHIFT-{i}"), "work_center": c,
                   "start_local": "00:00", "end_local": "23:59"})
        })
        .collect();
    let result = async {
        editor
            .call_ok(
                "create_mes_settings_draft",
                json!({"draft_id": "WA-HOST", "base_version": 1, "idempotency_key": "wa-host",
                       "work_centers": centers, "shifts": shifts}),
            )
            .await?;
        let preview = editor
            .call_ok("preview_mes_settings_draft", json!({"draft_id": "WA-HOST"}))
            .await?;
        editor
            .call_ok(
                "activate_mes_settings_draft",
                json!({"draft_id": "WA-HOST", "idempotency_key": "wa-host-activate",
                       "reason": "AgentDeck 启动 W-A", "candidate_fingerprint":
                       preview["candidate_fingerprint"]}),
            )
            .await
    }
    .await;
    editor.close().await;
    result.map(|_| ())
}

/// 受信通道的会话与它打开的运行。受信通道是能写的那条：现在不再用完即关，
/// 而是交给后台控制器（`features/control`）持有，用来推进时间、重置。
pub struct Trusted {
    /// 受信连接（能调用 advance_to / open_from_base 等写工具）
    pub client: McpClient,
    /// 基础运行：重置时从它再派生一个新运行
    pub base_run: String,
    /// 带种子的运行：页面读到的就是它
    pub run_id: String,
    /// 受信回执里的场景指纹（可能缺失）
    pub fingerprint: Option<String>,
}

/// 第 2 步：用受信通道取得带种子的运行（受信通道保持打开，交给调用方）。
async fn open_trusted(
    cfg: &WorldConfig,
    run_db: &Path,
    settings_db: &Path,
) -> Result<Trusted, String> {
    let mut args = vec!["stdio".to_string(), "--world-execute".to_string()];
    args.extend(common_args(&cfg.site, run_db, settings_db));
    let mut client = McpClient::spawn(&cfg.mom_bin, &args).await?;
    let base = client
        .call_ok(
            "open_scenario",
            json!({"scenario_id": SCENARIO_ID, "version": SCENARIO_VERSION}),
        )
        .await?;
    let base_run = base["run_id"]
        .as_str()
        .ok_or("基础运行缺少 run_id")?
        .to_string();
    let (run_id, fingerprint) = derive_run(&mut client, &base_run, cfg.seed, "start").await?;
    Ok(Trusted {
        client,
        base_run,
        run_id,
        fingerprint,
    })
}

/// 从基础运行派生一个带种子的独立运行，返回 (运行编号, 指纹)。
/// 幂等键含 `tag` 与种子：同一个 tag 重试得到同一运行；重置时 tag 不同，得到全新运行。
async fn derive_run(
    client: &mut McpClient,
    base_run: &str,
    seed: u64,
    tag: &str,
) -> Result<(String, Option<String>), String> {
    let run = client
        .call_ok(
            "open_from_base",
            json!({"run_id": base_run, "idempotency_key": format!("agentdeck-{tag}-seed-{seed}"),
                   "seed": seed}),
        )
        .await?;
    let run_id = run["run_id"].as_str().ok_or("运行缺少 run_id")?.to_string();
    let fp = run
        .get("scenario_fingerprint")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok((run_id, fp))
}

/// 第 4 步：为某个运行启动只读连接，并读一次确认绑定可用。
async fn open_reader(
    cfg: &WorldConfig,
    run_db: &Path,
    settings_db: &Path,
    run_id: &str,
) -> Result<McpClient, ApiError> {
    let mut args = vec![
        "stdio".to_string(),
        "--world-read-only".to_string(),
        "--world-read-run".to_string(),
        run_id.to_string(),
    ];
    args.extend(common_args(&cfg.site, run_db, settings_db));
    let mut reader = McpClient::spawn(&cfg.mom_bin, &args)
        .await
        .map_err(|e| unavailable(format!("启动只读通道失败：{e}")))?;
    // 先读一次，确认绑定确实可用，再对外宣布
    reader
        .call_ok("get_run", json!({"run_id": run_id}))
        .await
        .map_err(|e| unavailable(format!("只读通道自检失败：{e}")))?;
    Ok(reader)
}

/// 重置用：从基础运行派生全新运行（`tag` 每次不同），核对指纹，换一条新的只读连接。
/// 指纹不一致时不发布新绑定。返回 (新运行编号, 新只读连接, 对齐状态)。
pub async fn reopen_run(
    cfg: &WorldConfig,
    work_dir: &Path,
    trusted: &mut McpClient,
    base_run: &str,
    tag: &str,
) -> Result<(String, McpClient, Alignment), ApiError> {
    let (run_id, fingerprint) = derive_run(trusted, base_run, cfg.seed, tag)
        .await
        .map_err(|e| unavailable(format!("重新打开仿真运行失败：{e}")))?;
    let alignment =
        compare_fingerprint(cfg.expected_fingerprint.as_deref(), fingerprint.as_deref())
            .map_err(|summary| ApiError::new(ErrorCode::WorldFingerprint, summary))?;
    let reader = open_reader(
        cfg,
        &work_dir.join("runs.sqlite"),
        &work_dir.join("settings.sqlite"),
        &run_id,
    )
    .await?;
    Ok((run_id, reader, alignment))
}

/// 准备世界、核对指纹、发布只读绑定，返回可用的世界状态与后台控制器。
/// `work_dir` 是 MOM-MCP 专用目录（运行库、设置库），每次启动都会清空重建，保证可重现。
pub async fn start_with_control(
    cfg: &WorldConfig,
    work_dir: &Path,
) -> Result<(WorldState, Controller), ApiError> {
    // 每次从干净状态开始：同场景同种子两次启动，读数才会一致
    if work_dir.exists() {
        std::fs::remove_dir_all(work_dir)
            .map_err(|e| unavailable(format!("无法清理世界工作目录：{e}")))?;
    }
    std::fs::create_dir_all(work_dir)
        .map_err(|e| unavailable(format!("无法创建世界工作目录：{e}")))?;
    let run_db = work_dir.join("runs.sqlite");
    let settings_db = work_dir.join("settings.sqlite");

    publish_site_settings(cfg, &settings_db)
        .await
        .map_err(|e| unavailable(format!("准备站点设置失败：{e}")))?;
    let trusted = open_trusted(cfg, &run_db, &settings_db)
        .await
        .map_err(|e| unavailable(format!("打开仿真运行失败：{e}")))?;

    // 指纹核对必须在发布只读绑定之前
    let alignment = compare_fingerprint(
        cfg.expected_fingerprint.as_deref(),
        trusted.fingerprint.as_deref(),
    )
    .map_err(|summary| ApiError::new(ErrorCode::WorldFingerprint, summary))?;

    // 发布绑定：只读连接 + 唯一运行
    let reader = open_reader(cfg, &run_db, &settings_db, &trusted.run_id).await?;
    let world = WorldState::connected(reader, trusted.run_id.clone(), alignment, cfg.sim_speed);
    let controller = Controller::new(cfg.clone(), work_dir.to_path_buf(), trusted);
    Ok((world, controller))
}

/// 只启动世界、不要后台控制器（03 的接口，测试和只读场景用）：控制器随即关闭受信通道。
pub async fn start(cfg: &WorldConfig, work_dir: &Path) -> Result<WorldState, ApiError> {
    let (world, controller) = start_with_control(cfg, work_dir).await?;
    controller.shutdown().await;
    Ok(world)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP: &str =
        "factory-v1:sha256:fd3935b0c69298ce9a8af7e6666c48af1130be593a378f64419b9166a7c601d8";

    #[test]
    fn 指纹一致才记已对齐() {
        assert_eq!(
            compare_fingerprint(Some(FP), Some(FP)),
            Ok(Alignment::Aligned)
        );
    }

    #[test]
    fn 指纹不一致时给脱敏摘要且不含完整摘要() {
        let other = FP.replace("fd3935b0", "00000000");
        let err = compare_fingerprint(Some(FP), Some(&other)).unwrap_err();
        assert!(err.contains("期望") && err.contains("实际"));
        assert!(err.contains("factory-v1:sha256:fd3935b0c692…"));
        assert!(!err.contains(FP), "不得出现完整指纹");
    }

    #[test]
    fn 指纹缺失不记已对齐() {
        assert_eq!(
            compare_fingerprint(Some(FP), None),
            Ok(Alignment::FingerprintMissing)
        );
        assert_eq!(
            compare_fingerprint(None, None),
            Ok(Alignment::FingerprintMissing)
        );
    }

    #[test]
    fn 没有期望值只记未核对() {
        assert_eq!(
            compare_fingerprint(None, Some(FP)),
            Ok(Alignment::NotChecked)
        );
    }

    #[test]
    fn 脱敏只保留前缀和前_12_位() {
        assert_eq!(mask_fingerprint(FP), "factory-v1:sha256:fd3935b0c692…");
        assert_eq!(mask_fingerprint("abc"), "abc…");
    }
}
