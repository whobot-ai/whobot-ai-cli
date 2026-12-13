#!/bin/sh
# Install only the selected native tool and its Linux CPU libraries.
set -eu
case "${1:-}" in
 llm) tool=llama-completion ;;
 tts) tool=llama-tts ;;
 embed) tool=llama-embedding ;;
 *) echo 'usage: scripts/runtime.sh llm|tts|embed' >&2; exit 2 ;;
esac
test "$(uname -sm)" = 'Linux x86_64'
if [ -n "${WHOBOT_AI_MOUNT:-}" ]; then mountpoint -q "$WHOBOT_AI_MOUNT" || exit 1; fi
if [ -n "${WHOBOT_AI_HOME:-}" ]; then test -d "$WHOBOT_AI_HOME"; fi
root=${WHOBOT_AI_HOME:-$HOME/.local/share/whobot-ai}
mkdir -p "$root/runtime"
tmp=$(mktemp -d "$root/download.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
curl --proto '=https' -fsSL --retry 2 https://github.com/ggml-org/llama.cpp/releases/download/b13171/llama-b13171-bin-ubuntu-x64.tar.gz -o "$tmp/archive"
echo "9dfd06783e12d2d03db426fa77497f380acea847b8b3ce1c24b9d6b11b401e9b  $tmp/archive" | sha256sum -c -
tar xzf "$tmp/archive" --strip-components=1 -C "$tmp"
if [ "$1" = embed ]; then
 engine="$(dirname "$0")/embed-cpu/llama-embedding"
 if [ -f "$engine" ]; then
  echo "2e075d07a91530fca647e41bc8f379dbc478ebbd98d84e1872ba6dd177a0ac0d  $engine" | sha256sum -c -
  cp "$engine" "$tmp/$tool"
 else
  mkdir "$tmp/source"
  (
   cd "$tmp/source"
   curl -fsSL --proto '=https' --retry 2 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/b13171 -o src.tar.gz
   echo '87436fb8d5c089eb4949cb6cc5374108dfb30617b9f57cf4f886295cc4133499  src.tar.gz' | sha256sum -c -
   tar xzf src.tar.gz --strip-components=1
   g++ -O2 -std=c++17 -Icommon -Iinclude -Iggml/include -Ivendor -Itools/mtmd examples/embedding/embedding.cpp -L.. -Wl,-rpath,'$ORIGIN' -lllama-common -lllama -lggml -lggml-base -pthread -o ../llama-embedding
  )
 fi
fi
for f in "$tmp/$tool" "$tmp"/libggml*.so* "$tmp"/libllama.so* "$tmp"/libllama-common.so* "$tmp"/libmtmd.so* "$tmp"/LICENSE*; do
 mv -f "$f" "$root/runtime/"
done
if [ "$1" = llm ]; then mv -f "$tmp/libllama-completion-impl.so" "$root/runtime/"; fi
"$root/runtime/$tool" --version
if [ "$1" = tts ]; then
 cpu="$(dirname "$0")/tts-cpu/libmtmd.so.1"
 if [ -f "$cpu" ]; then
  echo "36ae732a1587d76cee54b883341472c9a211a160d171bc269beaffd27485f92a  $cpu" | sha256sum -c -
  mkdir -p "$root/runtime/tts-cpu"
  cp "$cpu" "$tmp/libmtmd-cpu"
  mv "$tmp/libmtmd-cpu" "$root/runtime/tts-cpu/libmtmd.so.1"
 elif [ ! -f "$root/runtime/tts-cpu/libmtmd.so.1" ]; then
  echo 'Standard backend ready. For reduced CPU memory use run scripts/build-tts-cpu.sh.' >&2
 fi
fi
