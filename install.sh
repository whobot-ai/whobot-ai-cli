#!/bin/sh
set -eu
main() {
  mode=${1:-minimal}
  case "$mode" in minimal|standard|full) ;; *) echo 'usage: sh install.sh [minimal|standard|full]' >&2; exit 2;; esac
  [ "$#" -le 1 ] && [ "$(uname -sm)" = "Linux x86_64" ] || { echo 'Expected Linux x86_64 and at most one mode' >&2; exit 1; }
  dir=$HOME/.local/lib/whobot-ai
  bin=$HOME/.local/bin/whobot-ai
  mkdir -p "$HOME/.local/lib" "$HOME/.local/bin"
  if [ -L "$dir" ] || { [ -e "$dir" ] && [ ! -f "$dir/.whobot-managed" ]; }; then
    echo "Unmanaged directory: $dir" >&2; exit 1
  fi
  if [ -e "$bin" ] || [ -L "$bin" ]; then
    [ "$(readlink "$bin")" = "$dir/whobot-ai" ] || { echo "Existing command: $bin" >&2; exit 1; }
  fi
  tmp=$(mktemp -d "$HOME/.local/lib/whobot.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  base=https://github.com/whobot-ai/whobot-ai-cli/releases/download/v0.2.1
  pkg=whobot-ai-linux-x64.tar.gz
  for item in SHA256SUMS "$pkg"; do
    if [ -n "${WHOBOT_DIST_DIR:-}" ]; then
      cp "$WHOBOT_DIST_DIR/$item" "$tmp/$item"
    else
      curl --proto '=https' -fsSL --retry 2 "$base/$item" -o "$tmp/$item"
    fi
  done
  (cd "$tmp"; awk -v p="$pkg" '$2==p' SHA256SUMS | sha256sum -c -)
  mkdir "$tmp/core"
  tar -xzf "$tmp/$pkg" -C "$tmp/core"
  "$tmp/core/whobot-ai" --version
  if [ -f "$dir/phone.dat" ]; then cp "$dir/phone.dat" "$tmp/core/phone.dat"; fi
  sh "$tmp/core/scripts/phone-data.sh" "$tmp/core"
  mkdir -p "$dir"
  touch "$dir/.whobot-managed"
  find "$tmp/core" -type f | while IFS= read -r file; do
    dest=$dir/${file#"$tmp/core/"}
    mkdir -p "$(dirname "$dest")"
    mv -fT "$file" "$dest"
  done
  if [ ! -L "$bin" ]; then ln -s "$dir/whobot-ai" "$bin"; fi
  case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *)
      case "${SHELL:-}" in */zsh) rc=$HOME/.zshrc;; */bash) rc=$HOME/.bashrc;; *) rc=$HOME/.profile;; esac
      line='export PATH="$HOME/.local/bin:$PATH" # whobot-ai'
      if [ -z "${WHOBOT_NO_PATH:-}" ] && ! grep -Fqx "$line" "$rc" 2>/dev/null; then
        printf '\n%s\n' "$line" >> "$rc"
      fi
      echo "Open a new terminal or use $bin"
      ;;
  esac
  "$bin" setup "$mode"
  echo 'Ready. Try whobot-ai --help'
}
main "$@"
