#!/bin/bash
# Run inside an isolated release build with sibling model cache, pipx, uv and Node.
set -euo pipefail
testhome=$(mktemp -d "$PWD/target/pkqa.XXXXXX")
trap 'rm -rf "$testhome"' EXIT
export HOME=$testhome
unset WHOBOT_PHONE_DB WHOBOT_AI_MOUNT WHOBOT_AI_HOME
export WHOBOT_DIST_DIR=$PWD/target/dist
wheel=$(realpath target/dist/*.whl)
tarball=$(realpath target/dist/*.tgz)
pip install --no-deps --target "$HOME/py" "$wheel"
export PYTHONPATH=$HOME/py
"$HOME/py/bin/whobot-ai" --version
"$HOME/py/bin/whobot-ai" phone 13800138000 --json|python -c 'import sys,json; assert json.load(sys.stdin)["city"]=="北京"'
unset PYTHONPATH
uv tool install "$wheel" --offline --python "$(which python)"
"$HOME/.local/bin/whobot-ai" --offline phone 13800138000
uvx --offline --from "$wheel" whobot-ai setup full --dry-run
export PIPX_HOME=$HOME/pipx PIPX_BIN_DIR=$HOME/pxbin
pipx install "$wheel"
"$PIPX_BIN_DIR/whobot-ai" --version
npm install -g --prefix "$HOME/npm" --no-audit "$tarball"
"$HOME/npm/bin/whobot-ai" --version
npx -y --offline --package "$tarball" whobot-ai --offline phone 13800138000
mkdir -p "$HOME/.local/share/whobot-ai/models"
cp -al ../models/sensevoice "$HOME/.local/share/whobot-ai/models/"
"$HOME/npm/bin/whobot-ai" setup asr
"$HOME/.local/bin/whobot-ai" --offline asr ../samples/zh.wav
cp -al ../models/{qwen3,qwen3-tts-0.6b,qwen3-embedding} "$HOME/.local/share/whobot-ai/models/"
"$HOME/.local/bin/whobot-ai" setup full
"$HOME/.local/bin/whobot-ai" --offline embed hello > "$HOME/emb"
test -s "$HOME/emb"
test ! -f "$HOME/py/whobot_ai/phone.dat"
test ! -f "$HOME/npm/lib/node_modules/whobot-ai/whobot-asr"
if "$HOME/npm/bin/whobot-ai" uninstall; then exit 1; fi
echo PASS
