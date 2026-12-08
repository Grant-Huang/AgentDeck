#!/usr/bin/env bash
# 取得并构建 MOM-MCP（仿真世界的来源），把可执行文件的路径打印到标准输出（最后一行）。
# 进度与错误信息都走标准错误，所以可以这样用：  bin="$(scripts/world/build_mom.sh)" || exit 1
#
# 做法：源码放 .tmp/MOM-MCP（不进仓库），固定在下面这个提交，保证大家用同一份；
# 构建产物放 .tmp/mom-target，不污染别的目录。工具链版本由 MOM-MCP 自己的 rust-toolchain.toml 决定。
# 需要：git、cargo，能访问 GitHub 与包仓库。失败时给出明确原因，不绕过。
#
# 想换版本：MOM_MCP_REF=<完整提交号> scripts/world/build_mom.sh
set -u
cd "$(dirname "$0")/../.."

REPO_URL="${MOM_MCP_URL:-https://github.com/Grant-Huang/MOM-MCP.git}"
# 已含 R10 只读通道（#253）与 W-A 宿主启动说明（#265）的提交
REF="${MOM_MCP_REF:-11e4b49b502a351ea3e8b48f5c51ce38c9ef9026}"
SRC=".tmp/MOM-MCP"
TARGET=".tmp/mom-target"

die() { echo "失败：$*" >&2; exit 1; }

command -v git >/dev/null || die "没找到 git"
command -v cargo >/dev/null || die "没找到 cargo，请先安装 Rust（版本见 README）"

mkdir -p .tmp
if [ ! -d "$SRC/.git" ]; then
  echo "克隆 MOM-MCP…" >&2
  git clone --quiet "$REPO_URL" "$SRC" >&2 \
    || die "无法克隆 $REPO_URL（检查网络与仓库权限）"
fi
if [ "$(git -C "$SRC" rev-parse HEAD 2>/dev/null)" != "$REF" ]; then
  echo "切换到固定提交 ${REF:0:10}…" >&2
  git -C "$SRC" fetch --quiet origin "$REF" >&2 \
    || die "拉取提交 $REF 失败（检查网络与仓库权限）"
  git -C "$SRC" checkout --quiet --detach "$REF" >&2 \
    || die "切换到提交 $REF 失败"
fi

echo "构建 MOM-MCP（首次约 1 分钟）…" >&2
CARGO_TARGET_DIR="$(pwd)/$TARGET" cargo build --release --manifest-path "$SRC/Cargo.toml" >&2 \
  || die "MOM-MCP 构建失败（上面是 cargo 的输出）"

BIN="$(pwd)/$TARGET/release/mom-mcp"
[ -x "$BIN" ] || die "构建完成但找不到可执行文件 $BIN"
echo "$BIN"
