"""Build package-manager distributions from a verified Linux release (Python 3.11+, wheel, npm)."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

repo = Path(__file__).resolve().parent.parent
dist = repo / "target/dist"
version = tomllib.loads((repo / "Cargo.toml").read_text())["package"]["version"]
url = "https://github.com/whobot-ai/whobot-ai-cli"
summary = "Local CPU speech recognition, speech synthesis, chat, embeddings and phone tools"
readme = (repo / "packaging/README.md").read_text()
archive = dist / "whobot-ai-linux-x64.tar.gz"
digest = hashlib.sha256(archive.read_bytes()).hexdigest()
if f"{digest}  {archive.name}" not in (dist / "SHA256SUMS").read_text().splitlines():
    raise ValueError("Core archive checksum mismatch")

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    data = root / "bundle"
    data.mkdir()
    subprocess.run(["tar", "xzf", archive, "-C", data], check=True)
    actual = subprocess.check_output([data / "whobot-ai", "--version"], text=True)
    if actual.strip() != f"whobot-ai {version}":
        raise ValueError(actual)

    npm = root / "npm"
    shutil.copytree(data, npm)
    (npm / "README.md").write_text(readme)
    (npm / "cli.sh").write_text('#!/bin/sh\nexec "$(dirname "$(realpath "$0")")/whobot-ai" "$@"\n')
    (npm / "cli.sh").chmod(0o755)
    (npm / "package.json").write_text(json.dumps({
        "name": "whobot-ai", "version": version, "license": "Apache-2.0",
        "description": summary, "homepage": url, "repository": "github:whobot-ai/whobot-ai-cli",
        "bin": {"whobot-ai": "cli.sh"}, "os": ["linux"], "cpu": ["x64"], "libc": ["glibc"],
        "keywords": ["cli", "speech", "asr", "tts", "qwen", "sensevoice", "mcp"],
    }, indent=2))
    subprocess.run(["npm", "pack", "--ignore-scripts", "--pack-destination", dist], cwd=npm, check=True)

    wheel = root / "wheel"
    pkg = wheel / "whobot_ai"
    shutil.copytree(data, pkg)
    # CPU helpers are payloads for the separately installed llama.cpp runtime.
    # Unpack them alongside its installer only when a runtime is requested.
    scripts = pkg / "scripts"
    subprocess.run(["tar", "czf", "runtime.tar.gz", "runtime.sh", "tts-cpu", "embed-cpu"],
                   cwd=scripts, check=True)
    for helper in ("tts-cpu", "embed-cpu"):
        shutil.rmtree(scripts / helper)
    (scripts / "runtime.sh").write_text('''#!/bin/sh
set -eu
staging=$(mktemp -d "$HOME/.local/share/whobot-ai/components/helpers.XXXXXX")
trap 'rm -rf "$staging"' EXIT
tar xzf "$(dirname "$0")/runtime.tar.gz" -C "$staging"
sh "$staging/runtime.sh" "$@"
''')
    (pkg / "__init__.py").write_text('''import os
from pathlib import Path
import sys


def main():
    binary = str(Path(__file__).with_name("whobot-ai"))
    os.execv(binary, [binary, *sys.argv[1:]])
''')
    info = wheel / f"whobot_ai-{version}.dist-info"
    info.mkdir()
    (info / "METADATA").write_text(f"""Metadata-Version: 2.4
Name: whobot-ai
Version: {version}
Summary: {summary}
License-Expression: Apache-2.0
Project-URL: Source, {url}
Project-URL: Issues, {url}/issues
Requires-Python: >=3.9
Description-Content-Type: text/markdown

{readme}""")
    (info / "WHEEL").write_text("Wheel-Version: 1.0\nGenerator: whobot-ai\nRoot-Is-Purelib: false\nTag: py3-none-manylinux_2_34_x86_64\n")
    (info / "entry_points.txt").write_text("[console_scripts]\nwhobot-ai = whobot_ai:main\n")
    subprocess.run(["wheel", "pack", "-d", dist, wheel], check=True)

(dist / "whobot-ai.rb").write_text(f'''class WhobotAi < Formula
  desc "Local voice, chat, embeddings and phone tools"
  homepage "{url}"
  url "{url}/releases/download/v{version}/{archive.name}"
  version "{version}"
  sha256 "{digest}"
  license "Apache-2.0"

  depends_on :linux
  depends_on arch: :x86_64

  def install
    libexec.install "whobot-ai", "scripts", "LICENSE", "NOTICES", "THIRD_PARTY.md"
    bin.install_symlink libexec/"whobot-ai"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/whobot-ai --version")
    assert_match "sensevoice", shell_output("#{{bin}}/whobot-ai --offline setup full --dry-run")
  end
end
''')
