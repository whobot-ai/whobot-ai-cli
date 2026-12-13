#!/bin/sh
set -eu
dir=$(dirname "$(dirname "$(realpath "$0")")")
bin=$HOME/.local/bin/whobot-ai
install_speech() {
    installed=$1
    if ! (cd "$installed"; sha256sum -c --status "$dir/scripts/asr.sha256" 2>/dev/null); then
      pkg=whobot-asr-linux-x64.tar.gz
      if [ -n "${WHOBOT_DIST_DIR:-}" ]; then
        cp "$WHOBOT_DIST_DIR/$pkg" "$tmp/$pkg"
      else
        curl --proto '=https' -fsSL --retry 2 "https://github.com/whobot-ai/whobot-ai-cli/releases/download/v0.2.2/$pkg" -o "$tmp/$pkg"
      fi
      (cd "$tmp"; sha256sum -c "$dir/scripts/archive.sha256")
      tar xzf "$tmp/$pkg" -C "$tmp" whobot-asr
      (cd "$tmp"; sha256sum -c "$dir/scripts/asr.sha256")
      mv "$tmp/whobot-asr" "$dir/"
    fi
}
if [ "$1" = refresh-asr ]; then
  tmp=$(mktemp -d "$dir/setup.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  install_speech "$HOME/.local/lib/whobot-ai"
  exit 0
fi
[ "$dir" = "$(realpath "$HOME/.local/lib/whobot-ai")" ] && [ -f "$dir/.whobot-managed" ] || exit 1
if [ "$1" = update ]; then
  tmp=$(mktemp -d "$HOME/.local/lib/whobot-update.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --connect-timeout 10 -fsSL --retry 2 https://github.com/whobot-ai/whobot-ai-cli/releases/latest/download/install.sh -o "$tmp/install.sh"
  sh "$tmp/install.sh"
  exit 0
fi
if [ "$1" = uninstall ]; then
  if [ "$(readlink "$bin" || true)" = "$HOME/.local/lib/whobot-ai/whobot-ai" ]; then unlink "$bin"; fi
  for rc in "$HOME/.bashrc" "$HOME/.zshrc" "$HOME/.profile"; do
    if [ -f "$rc" ] && grep -Fqx 'export PATH="$HOME/.local/bin:$PATH" # whobot-ai' "$rc"; then
      sed -i --follow-symlinks '/^export PATH="\$HOME\/\.local\/bin:\$PATH" # whobot-ai$/d' "$rc"
    fi
  done
  (cd "$dir"; rm -f whobot-ai whobot-asr ffmpeg phone.dat .whobot-managed LICENSE THIRD_PARTY.md NOTICES scripts/setup.sh scripts/runtime.sh scripts/phone-data.sh scripts/asr.sha256 scripts/archive.sha256 scripts/LLAMA-LICENSE scripts/tts-cpu/libmtmd.so.1 scripts/embed-cpu/llama-embedding
   rmdir scripts/tts-cpu scripts/embed-cpu scripts 2>/dev/null || :)
  rmdir "$dir" 2>/dev/null || :
  echo '已卸载 CLI，保留模型和运行时。'
  exit 0
fi
sh "$dir/scripts/phone-data.sh" "$dir"
case "$1" in minimal|phone) exit 0;; esac
tmp=$(mktemp -d "$dir/setup.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
case "$1" in
  asr|standard|full|melo)
    install_speech "$dir"
    if [ "$1" != melo ] && ! command -v ffmpeg >/dev/null && [ ! -x "$dir/ffmpeg" ]; then
      command -v unzip >/dev/null || { echo 'Install ffmpeg or unzip' >&2; exit 1; }
      curl --proto '=https' -fsSL --retry 2 https://files.pythonhosted.org/packages/a0/2d/43c8522a2038e9d0e7dbdf3a61195ecc31ca576fb1527a528c877e87d973/imageio_ffmpeg-0.6.0-py3-none-manylinux2014_x86_64.whl -o "$tmp/ffmpeg.whl"
      echo "c7e46fcec401dd990405049d2e2f475e2b397779df2519b544b8aab515195282  $tmp/ffmpeg.whl" | sha256sum -c -
      unzip -p "$tmp/ffmpeg.whl" 'imageio_ffmpeg/binaries/ffmpeg-linux-*' > "$tmp/ffmpeg"
      chmod +x "$tmp/ffmpeg"
      mv "$tmp/ffmpeg" "$dir/"
    fi
    ;;
esac
case "$1" in asr|melo) exit 0;; esac
sh "$dir/scripts/runtime.sh" "$1"
