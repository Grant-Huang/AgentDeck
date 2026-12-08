# 开发命令入口（macOS / Linux）。详细说明见 README.md。
.PHONY: up up-world down check test test-world smoke

# 仿真种子：同一场景、同一种子，每次启动读数一致（工单 03）
SEED ?= 42

# 启动服务端（8787）与前端（5173）；失败时给出明确原因
up:
	@scripts/dev.sh start

# 一条命令同时启动 MOM-MCP 只读通道（W-A 场景，种子 SEED）与 AgentDeck：
# 先取得并构建固定版本的 MOM-MCP（scripts/world/build_mom.sh），再带上环境变量启动
up-world:
	@bin="$$(scripts/world/build_mom.sh)" || exit 1; \
	AGENTDECK_MOM_BIN="$$bin" AGENTDECK_WORLD_SEED=$(SEED) scripts/dev.sh start

# 停止 make up / make up-world 启动的进程
down:
	@scripts/dev.sh stop

# 单元与接口测试（Rust）+ 前端类型检查
test:
	cargo test
	cd web && npm run typecheck

# 用真实 MOM-MCP 的世界时钟测试（默认被忽略的那几条）
test-world:
	@bin="$$(scripts/world/build_mom.sh)" || exit 1; \
	AGENTDECK_MOM_BIN="$$bin" cargo test -p agentdeck-server --test world_flow -- --ignored

# 提交前一条命令：文档、地图、任务单三项检查 + 全部测试
check:
	python3 scripts/check_docs.py
	python3 scripts/check_maps.py
	python3 scripts/check_tasks.py
	$(MAKE) test

# 浏览器冒烟测试：用全新数据目录启动整套服务（登录测试需要“首次使用”状态），
# 并接入真实 MOM-MCP 只读通道（世界时钟测试需要）；测完无论成败都停止
smoke:
	@rm -rf .tmp/smoke-data
	@bin="$$(scripts/world/build_mom.sh)" || exit 1; \
	AGENTDECK_DATA_DIR=.tmp/smoke-data AGENTDECK_MOM_BIN="$$bin" AGENTDECK_WORLD_SEED=$(SEED) scripts/dev.sh start || exit 1; \
	cd web && npm run smoke; rc=$$?; cd .. && scripts/dev.sh stop; exit $$rc
