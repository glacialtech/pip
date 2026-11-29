#!/usr/bin/env bash
set -euo pipefail

REPO="glacialtech/pip"
ASSET="Pip-linux-x64.tar.gz"
URL="https://github.com/$REPO/releases/latest/download/$ASSET"

DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/pip"
INSTALL_DIR="$DATA_DIR/pip"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$DATA_DIR/applications"

arch="$(uname -m)"
if [ "$arch" != "x86_64" ] && [ "$arch" != "amd64" ]; then
  echo "pip ships x86_64 builds only right now (found $arch)." >&2
  exit 1
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -qO "$2" "$1"; }
else
  echo "pip needs curl or wget to download." >&2
  exit 1
fi

INCLUDE_OLLAMA=0
case "${PIP_WITH_OLLAMA:-}" in
  1|true|yes|y|Y) INCLUDE_OLLAMA=1 ;;
  0|false|no|n|N) INCLUDE_OLLAMA=0 ;;
  *)
    if [ -t 0 ] || [ -e /dev/tty ]; then
      echo ""
      echo "Choose your pip download option:"
      echo "  [1] pip without Ollama (lighter - Ollama will be greyed out in Settings)"
      echo "  [2] pip with Ollama included (installs Ollama for local AI models)"
      printf "Enter 1 or 2 [default: 1]: "
      read -r choice </dev/tty || choice="1"
      if [ "$choice" = "2" ]; then
        INCLUDE_OLLAMA=1
      fi
    fi
    ;;
esac

if [ "$INCLUDE_OLLAMA" -eq 1 ]; then
  if command -v ollama >/dev/null 2>&1; then
    echo "Ollama is already installed on this PC."
  else
    echo "Installing Ollama..."
    curl -fsSL https://ollama.com/install.sh | sh
  fi
else
  echo "Installing pip without Ollama (Ollama will be greyed out in Settings)."
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading pip ($URL)"
fetch "$URL" "$tmp/pip.tar.gz"

echo "Extracting"
tar -xzf "$tmp/pip.tar.gz" -C "$tmp"
src="$tmp/pip-linux-x64"
if [ ! -d "$src" ]; then
  src="$(find "$tmp" -maxdepth 1 -type d -iname 'pip*' | head -n1)"
fi
if [ ! -d "$src" ]; then
  echo "Unexpected archive layout." >&2
  exit 1
fi

echo "Installing to $INSTALL_DIR"
rm -rf "$INSTALL_DIR"
mkdir -p "$(dirname "$INSTALL_DIR")"
mv "$src" "$INSTALL_DIR"
chmod +x "$INSTALL_DIR/pip" 2>/dev/null || true
if [ -f "$INSTALL_DIR/chrome-sandbox" ]; then
  chmod 4755 "$INSTALL_DIR/chrome-sandbox" 2>/dev/null || true
fi

mkdir -p "$CONFIG_DIR"
if command -v python3 >/dev/null 2>&1; then
  python3 - "$CONFIG_DIR/config.json" "$INCLUDE_OLLAMA" <<'PY'
import json, os, sys
p, inc = sys.argv[1], sys.argv[2] == '1'
cfg = {}
if os.path.exists(p):
    try:
        cfg = json.load(open(p, 'r', encoding='utf-8')) or {}
    except Exception:
        cfg = {}
cfg['ollamaIncluded'] = inc
if not inc:
    cfg['manageOllama'] = False
    api = cfg.get('api') if isinstance(cfg.get('api'), dict) else {}
    if not api.get('provider') or api.get('provider') == 'local':
        api['provider'] = 'openai'
    cfg['api'] = api
elif 'manageOllama' not in cfg:
    cfg['manageOllama'] = False
with open(p, 'w', encoding='utf-8') as f:
    json.dump(cfg, f, indent=2)
PY
fi

mkdir -p "$BIN_DIR"
ln -sf "$INSTALL_DIR/pip" "$BIN_DIR/pip"

mkdir -p "$DESKTOP_DIR"
cat > "$DESKTOP_DIR/pip.desktop" <<EOF
[Desktop Entry]
Name=pip
Comment=Voice-first AI desktop companion
Exec=$INSTALL_DIR/pip %U
Icon=$INSTALL_DIR/pip.png
Terminal=false
Type=Application
Categories=Utility;AudioVideo;
EOF

echo
echo "pip installed."
case ":$PATH:" in
  *":$BIN_DIR:"*)
    echo "Run it with:  pip"
    ;;
  *)
    echo "Run it with:  $BIN_DIR/pip"
    echo "(add $BIN_DIR to your PATH to run 'pip' from anywhere)"
    ;;
esac
