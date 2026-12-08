# 开发命令入口（macOS / Linux）。详细说明见 README.md。
.PHONY: up down check test smoke

# 启动服务端（8787）与前端（5173）；失败时给出明确原因
up:
	@scripts/dev.sh start

# 停止 make up 启动的进程
down:
	@scripts/dev.sh stop

# 单元与接口测试（Rust）+ 前端类型检查
test:
	cargo test
	cd web && npm run typecheck

# 提交前一条命令：文档、地图、任务单三项检查 + 全部测试
check:
	python3 scripts/check_docs.py
	python3 scripts/check_maps.py
	python3 scripts/check_tasks.py
	$(MAKE) test

# 浏览器冒烟测试：用全新数据目录启动整套服务（登录测试需要“首次使用”状态），测完无论成败都停止
smoke:
	@rm -rf .tmp/smoke-data
	@AGENTDECK_DATA_DIR=.tmp/smoke-data scripts/dev.sh start
	@cd web && npm run smoke; rc=$$?; cd .. && scripts/dev.sh stop; exit $$rc
