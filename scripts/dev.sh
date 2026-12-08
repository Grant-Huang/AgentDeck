#!/usr/bin/env bash
# 本机一条命令启动/停止整套服务（服务端 + 前端）。用法：scripts/dev.sh start|stop
# 进程号与日志放在 .run/（不进仓库）。失败时打印明确原因，并以非 0 退出。
set -u
cd "$(dirname "$0")/.."

RUN_DIR=".run"
API_PORT="${AGENTDECK_PORT:-8787}"
WEB_PORT=5173
export AGENTDECK_PORT="$API_PORT"
export AGENTDECK_DATA_DIR="${AGENTDECK_DATA_DIR:-data}"

die() { echo "失败：$*" >&2; exit 1; }

# 端口是否被占用
port_busy() { lsof -iTCP:"$1" -sTCP:LISTEN >/dev/null 2>&1; }

# 结束某个 pid 文件记录的进程（连同它的子进程）
kill_pidfile() {
  local f="$RUN_DIR/$1.pid"
  [ -f "$f" ] || return 0
  local pid; pid="$(cat "$f")"
  # 先结束子进程（npm 会再起 node），再结束自己
  pkill -P "$pid" 2>/dev/null
  kill "$pid" 2>/dev/null
  rm -f "$f"
}

# 等某个地址能访问，最多 N 秒；第 3 个参数是对应进程号，进程提前退出就立刻放弃
wait_url() {
  local url="$1" secs="$2" pid="$3" i=0
  while [ "$i" -lt "$secs" ]; do
    curl -fsS "$url" >/dev/null 2>&1 && return 0
    kill -0 "$pid" 2>/dev/null || return 1
    sleep 1; i=$((i + 1))
  done
  return 1
}

start() {
  command -v cargo >/dev/null || die "没找到 cargo，请先安装 Rust（版本见 README）"
  command -v npm >/dev/null || die "没找到 npm，请先安装 Node（版本见 README）"
  [ ! -f "$RUN_DIR/server.pid" ] || die "已在运行，请先执行 make down"
  port_busy "$API_PORT" && die "服务端端口 $API_PORT 已被占用（可用 AGENTDECK_PORT 换端口）"
  port_busy "$WEB_PORT" && die "前端端口 $WEB_PORT 已被占用，请先释放"
  mkdir -p "$RUN_DIR"

  echo "构建服务端…"
  cargo build -p agentdeck-server >"$RUN_DIR/build.log" 2>&1 \
    || { tail -20 "$RUN_DIR/build.log" >&2; die "服务端构建失败，完整日志见 $RUN_DIR/build.log"; }

  if [ ! -d web/node_modules ]; then
    echo "安装前端依赖…"
    (cd web && npm ci >"../$RUN_DIR/npm.log" 2>&1) \
      || { tail -20 "$RUN_DIR/npm.log" >&2; die "前端依赖安装失败，日志见 $RUN_DIR/npm.log"; }
  fi

  # 服务端：直接运行 cargo 构建出的可执行文件
  local bin; bin="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')/debug/agentdeck-server"
  nohup "$bin" >"$RUN_DIR/server.log" 2>&1 &
  echo $! >"$RUN_DIR/server.pid"
  wait_url "http://127.0.0.1:$API_PORT/api/health" 20 "$(cat "$RUN_DIR/server.pid")" \
    || { cat "$RUN_DIR/server.log" >&2; kill_pidfile server; die "服务端启动失败或 20 秒内未就绪，原因见上"; }

  # 注意：cd 与后台启动要分开写，否则 pid 会写到错误的目录
  (cd web || exit 1; nohup npm run dev >"../$RUN_DIR/web.log" 2>&1 &
   echo $! >"../$RUN_DIR/web.pid")
  wait_url "http://127.0.0.1:$WEB_PORT/" 30 "$(cat "$RUN_DIR/web.pid")" \
    || { cat "$RUN_DIR/web.log" >&2; kill_pidfile web; kill_pidfile server; die "前端启动失败或 30 秒内未就绪，原因见上"; }

  echo "已启动：打开 http://127.0.0.1:$WEB_PORT/ （停止：make down）"
}

stop() {
  kill_pidfile web
  kill_pidfile server
  echo "已停止"
}

case "${1:-}" in
  start) start ;;
  stop) stop ;;
  *) die "用法：scripts/dev.sh start|stop" ;;
esac
