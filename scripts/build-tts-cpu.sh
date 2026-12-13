#!/bin/sh
# Rebuild only the audio library against llama.cpp b13171 Linux x64.
set -eu
test "$(uname -sm)" = 'Linux x86_64'
if [ -n "${WHOBOT_AI_MOUNT:-}" ]; then mountpoint -q "$WHOBOT_AI_MOUNT" || exit 1; fi
base=$(realpath "$(dirname "$0")")
runtime=$(realpath "${WHOBOT_AI_HOME:-$HOME/.local/share/whobot-ai}/runtime")
"$runtime/llama-tts" --version 2>&1 | grep -q 'build 13171' || { echo 'Run scripts/runtime.sh tts first' >&2; exit 1; }
tmp=$(mktemp -d "$runtime/build.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
curl -fsSL --proto '=https' --retry 2 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/b13171 -o src.tar.gz
echo '87436fb8d5c089eb4949cb6cc5374108dfb30617b9f57cf4f886295cc4133499  src.tar.gz' | sha256sum -c -
tar xzf src.tar.gz --strip-components=1
patch -p1 <"$base/tts-cpu.patch"
cmake -G 'Unix Makefiles' -S . -B native -DCMAKE_BUILD_TYPE=Release -DGGML_NATIVE=OFF \
 -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_SERVER=OFF \
 -DMTMD_VIDEO=OFF -DGGML_CCACHE=OFF
dir=tools/mtmd/CMakeFiles/mtmd.dir
objs=$(sed -n 's/^.*: \(tools\/mtmd\/CMakeFiles\/mtmd.dir\/.*\.o\)$/\1/p' native/$dir/build.make |sort -u)
test -n "$objs"
make -C native -j"${JOBS:-4}" -f "$dir/build.make" $objs
g++ -O3 -shared -Wl,-soname,libmtmd.so.1 -Wl,-rpath,'$ORIGIN' -o libmtmd.so.1 \
 native/$dir/*.cpp.o native/$dir/Unity/*.o -L"$runtime" -lllama -lggml -lggml-base -pthread
LD_LIBRARY_PATH="$tmp:$runtime" "$runtime/llama-tts" --version
mkdir -p "$runtime/tts-cpu"
mv libmtmd.so.1 "$runtime/tts-cpu/"
