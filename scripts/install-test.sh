#!/bin/sh
# Exercise a release with a disposable home. Requires a local package and network.
set -eu
export WHOBOT_DIST_DIR=$PWD/target/dist
sandbox=$(mktemp -d "$PWD/target/install-test.XXXXXX")
trap 'rm -rf "$sandbox"' EXIT
export HOME="$sandbox/test home" SHELL=/bin/bash
unset WHOBOT_AI_HOME WHOBOT_AI_MOUNT WHOBOT_NO_PATH WHOBOT_PHONE_DB
bin=$HOME/.local/bin/whobot-ai
data=$HOME/.local/share/whobot-ai
if sh install.sh typo; then exit 1; fi
test ! -d "$HOME"
sh install.sh
"$bin" phone 13800138000 | grep 北京
test ! -d "$data"
if "$bin" llm '你好' </dev/null; then exit 1; fi
test ! -d "$data"
sh install.sh minimal
test "$(grep -c whobot-ai "$HOME/.bashrc")" = 1
mkdir "$sandbox/bad"
cp "$WHOBOT_DIST_DIR/SHA256SUMS" "$sandbox/bad/"
touch "$sandbox/bad/whobot-ai-linux-x64.tar.gz"
if WHOBOT_DIST_DIR="$sandbox/bad" sh install.sh; then exit 1; fi
"$bin" --version
if command -v script >/dev/null; then
  printf 'n\n' | script -qec '"$HOME/.local/bin/whobot-ai" llm hi' /dev/null > "$sandbox/refused" || :
  grep 已取消 "$sandbox/refused"
  test ! -d "$data"
  printf 'y\n' | script -qec '"$HOME/.local/bin/whobot-ai" llm hi -n 12' /dev/null > "$sandbox/accepted" || { tail "$sandbox/accepted"; exit 1; }
  tail -5 "$sandbox/accepted"
  test "$(ls "$data/models")" = qwen3
fi
"$bin" uninstall
test ! -L "$bin"
test ! -d "$HOME/.local/lib/whobot-ai"
if grep -q whobot-ai "$HOME/.bashrc"; then exit 1; fi
echo PASS
