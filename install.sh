#!/usr/bin/env bash
set -euo pipefail

REPO="rinfys/pip"
ASSET="Pip-linux-x64.tar.gz"
URL="https://github.com/$REPO/releases/latest/download/$ASSET"

DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
INSTALL_DIR="$DATA_DIR/pip"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$DATA_DIR/applications"

arch="$(uname -m)"
if [ "$arch" != "x86_64" ] && [ "$arch" != "amd64" ]; then
  echo "Pip ships x86_64 builds only right now (found $arch)." >&2
  exit 1
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -qO "$2" "$1"; }
else
  echo "Pip needs curl or wget to download." >&2
  exit 1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading Pip ($URL)"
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

mkdir -p "$BIN_DIR"
ln -sf "$INSTALL_DIR/pip" "$BIN_DIR/pip"

mkdir -p "$DESKTOP_DIR"
cat > "$DESKTOP_DIR/pip.desktop" <<EOF
[Desktop Entry]
Name=Pip
Comment=Voice-first AI desktop companion
Exec=$INSTALL_DIR/pip %U
Icon=$INSTALL_DIR/pip.png
Terminal=false
Type=Application
Categories=Utility;AudioVideo;
EOF

echo
echo "Pip installed."
case ":$PATH:" in
  *":$BIN_DIR:"*)
    echo "Run it with:  pip"
    ;;
  *)
    echo "Run it with:  $BIN_DIR/pip"
    echo "(add $BIN_DIR to your PATH to run 'pip' from anywhere)"
    ;;
esac
