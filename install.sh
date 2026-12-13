#!/bin/sh
set -eu
usage() {
  cat <<'HELP'
WhoBot AI · Linux x86_64
  sh install.sh             最简安装，离线号码库，零 AI 模型
  sh install.sh standard    转写、对话、语音合成，模型约 1.30 GiB
  sh install.sh full        再加文本向量，模型共约 1.90 GiB
  sh install.sh --help      查看帮助
HELP
}
main() {
  mode=${1:-minimal}
  case "$mode" in
    -h|--help) usage; exit 0 ;;
    minimal|standard|full) ;;
    --minimal|--standard|--full) mode=${mode#--} ;;
    *) usage >&2; exit 2 ;;
  esac
  [ "$#" -le 1 ] || { usage >&2; exit 2; }
  [ "$(uname -sm)" = "Linux x86_64" ] || { echo "检测到 $(uname -sm)，当前预编译包仅支持 Linux x86_64。" >&2; exit 1; }
  for tool in curl tar gzip sha256sum awk find realpath; do
    command -v "$tool" >/dev/null || { echo "缺少 $tool，请安装后重试。" >&2; exit 1; }
  done
  dir=$HOME/.local/lib/whobot-ai
  bin=$HOME/.local/bin/whobot-ai
  mkdir -p "$HOME/.local/lib" "$HOME/.local/bin"
  if [ -L "$dir" ] || { [ -e "$dir" ] && [ ! -f "$dir/.whobot-managed" ]; }; then
    echo "目录已存在，未覆盖 $dir" >&2; exit 1
  fi
  if [ -e "$bin" ] || [ -L "$bin" ]; then
    [ "$(readlink "$bin")" = "$dir/whobot-ai" ] || { echo "命令已存在，未覆盖 $bin" >&2; exit 1; }
  fi
  tmp=$(mktemp -d "$HOME/.local/lib/whobot.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  base=https://github.com/whobot-ai/whobot-ai-cli/releases/download/v0.2.2
  pkg=whobot-ai-linux-x64.tar.gz
  echo "正在安装 WhoBot AI · $mode"
  for item in SHA256SUMS "$pkg"; do
    if [ -n "${WHOBOT_DIST_DIR:-}" ]; then
      cp "$WHOBOT_DIST_DIR/$item" "$tmp/$item"
    else
      curl --proto '=https' --connect-timeout 10 -fsSL --retry 2 "$base/$item" -o "$tmp/$item"
    fi
  done
  (cd "$tmp"; awk -v p="$pkg" '$2==p {print $1 "  " p}' SHA256SUMS | sha256sum --quiet -c -) || {
    echo '安装包校验失败，请重新运行安装命令。' >&2; exit 1
  }
  mkdir "$tmp/core"
  tar -xzf "$tmp/$pkg" -C "$tmp/core"
  "$tmp/core/whobot-ai" --version
  if [ -f "$dir/phone.dat" ]; then cp "$dir/phone.dat" "$tmp/core/phone.dat"; fi
  sh "$tmp/core/scripts/phone-data.sh" "$tmp/core"
  if [ -x "$dir/whobot-asr" ]; then
    sh "$tmp/core/scripts/setup.sh" refresh-asr
  fi
  mkdir -p "$dir"
  touch "$dir/.whobot-managed"
  find "$tmp/core" -type f | while IFS= read -r file; do
    dest=$dir/${file#"$tmp/core/"}
    mkdir -p "$(dirname "$dest")"
    mv -fT "$file" "$dest"
  done
  if [ ! -L "$bin" ]; then ln -s "$dir/whobot-ai" "$bin"; fi
  cmd=whobot-ai
  if [ "$(command -v whobot-ai || true)" != "$bin" ]; then
    cmd='"$HOME/.local/bin/whobot-ai"'
    case "${SHELL:-}" in */zsh) rc=$HOME/.zshrc;; */bash) rc=$HOME/.bashrc;; *) rc=$HOME/.profile;; esac
    line='export PATH="$HOME/.local/bin:$PATH" # whobot-ai'
    if [ -z "${WHOBOT_NO_PATH:-}" ]; then
      if ! grep -Fqx "$line" "$rc" 2>/dev/null; then
        printf '\n%s\n' "$line" >> "$rc"
      fi
      echo "已配置 $rc。当前终端可执行以下命令启用简写。"
      echo '  export PATH="$HOME/.local/bin:$PATH"'
    fi
  fi
  if [ "$mode" != minimal ]; then
    "$bin" setup "$mode" || { echo "基本安装已完成。继续安装请运行 $cmd setup $mode" >&2; exit 1; }
  fi
  "$bin" phone 13800138000 >/dev/null
  echo '安装完成。现在可以试试'
  echo "  $cmd phone 13800138000"
  echo "  $cmd llm '你好'"
  if [ "$mode" = minimal ]; then echo '最简模式不额外下载模型。首次在交互终端使用 AI 功能时会先询问。'; fi
}
main "$@"
