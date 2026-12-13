#!/bin/sh
# Run from the repository root with the tested CPU helpers in $1.
set -eu
out=$PWD/target/dist
mkdir -p "$out"
core=$(mktemp -d)
trap 'rm -rf "$core"' EXIT
mkdir -p "$core/scripts/tts-cpu" "$core/scripts/embed-cpu"
cp target/release/whobot-ai LICENSE THIRD_PARTY.md "$core/"
cp scripts/setup.sh scripts/phone-data.sh scripts/runtime.sh scripts/LLAMA-LICENSE "$core/scripts/"
cp "$1/tts-cpu/libmtmd.so.1" "$core/scripts/tts-cpu/"
cp "$1/llama-embedding" "$core/scripts/embed-cpu/"
(cd target/release; sha256sum whobot-asr) > "$core/scripts/asr.sha256"
python3 - > "$core/NOTICES" <<'PY'
from pathlib import Path
import tomllib
registry = Path.home()/'.cargo/registry/src'
for p in tomllib.loads(Path('Cargo.lock').read_text())['package']:
    name = p['name']+'-'+p['version']
    for folder in registry.glob('*/'+name):
        print(name)
        for f in sorted(folder.iterdir()):
            if f.is_file() and f.name.upper().startswith(('LICENSE','COPYING','NOTICE')):
                print(f.read_text(errors='replace'))
        break
PY
for path in k2-fsa/sherpa-onnx/v1.13.8/LICENSE microsoft/onnxruntime/v1.28.2/LICENSE microsoft/onnxruntime/v1.28.2/ThirdPartyNotices.txt; do
  echo "$path" >> "$core/NOTICES"
  curl -fsSL --retry 2 "https://raw.githubusercontent.com/$path" >> "$core/NOTICES"
done
cp install.sh "$out/"
tar czf "$out/whobot-asr-linux-x64.tar.gz" -C target/release whobot-asr -C "$core" NOTICES THIRD_PARTY.md
(cd "$out"; sha256sum whobot-asr-linux-x64.tar.gz) > "$core/scripts/archive.sha256"
tar czf "$out/whobot-ai-linux-x64.tar.gz" -C "$core" .
(cd "$out"; sha256sum install.sh whobot-*.tar.gz > SHA256SUMS; ls -lh)
