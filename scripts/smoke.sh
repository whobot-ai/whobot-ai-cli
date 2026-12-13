#!/bin/sh
# Optional offline checks using installed models, after release build.
set -eu
bin=target/release/whobot-ai
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$bin" doctor
"$bin" phone 13800138000 --json | grep 中国移动
"$bin" phone '+44 20 7946 0958' --json | grep GB
"$bin" --offline asr "$WHOBOT_AI_HOME/samples/zh.wav" -o "$tmp/out.txt"
test -s "$tmp/out.txt"
if "$bin" asr "$WHOBOT_AI_HOME/samples/zh.wav" -o "$tmp/out.txt"; then exit 1; fi
if "$bin" asr /dev/null; then exit 1; fi
echo test >"$tmp/invalid.wav"
if "$bin" asr "$tmp/invalid.wav" -o "$tmp/invalid.txt"; then exit 1; fi
test ! -e "$tmp/invalid.txt"
printf '你好' | "$bin" --offline llm --prompt '用中文回答' -n 32 >"$tmp/reply"
grep -q "[^[:space:]]" "$tmp/reply"
cat "$tmp/reply"
if grep -F '[end of text]' "$tmp/reply"; then exit 1; fi
printf '你好\n/exit\n' | "$bin" llm chat -n 16
"$bin" tts '你好，欢迎使用语音助手。' -o "$tmp/speech.wav"
ffprobe -v error -show_entries stream=sample_rate,duration "$tmp/speech.wav"
"$bin" asr "$tmp/speech.wav"
