#!/usr/bin/env bash
set -euo pipefail

OWNER="${OWNER:-Zezi-Ray}"
REPO="${REPO:-codexsyncd}"
BIN_NAME="codexsyncd"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${VERSION:-latest}"
TARGET="aarch64-apple-darwin"
ASSET_NAME="${BIN_NAME}-${TARGET}.tar.gz"

os="$(uname -s)"
arch="$(uname -m)"

if [[ "$os" != "Darwin" ]]; then
  echo "codexsyncd installer currently supports macOS only." >&2
  exit 1
fi

if [[ "$arch" != "arm64" && "$arch" != "aarch64" ]]; then
  echo "Prebuilt codexsyncd binaries are currently published for Apple Silicon only." >&2
  echo "For Intel Macs, build from source or use cargo install --git." >&2
  exit 1
fi

if [[ "$VERSION" == "latest" ]]; then
  url="https://github.com/${OWNER}/${REPO}/releases/latest/download/${ASSET_NAME}"
else
  url="https://github.com/${OWNER}/${REPO}/releases/download/${VERSION}/${ASSET_NAME}"
fi

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

echo "Downloading ${url}"
curl -fsSL "$url" -o "$tmp_dir/$ASSET_NAME"

tar -xzf "$tmp_dir/$ASSET_NAME" -C "$tmp_dir"

mkdir -p "$INSTALL_DIR"
install -m 755 "$tmp_dir/$BIN_NAME" "$INSTALL_DIR/$BIN_NAME"

echo "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"

case ":$PATH:" in
  *":$INSTALL_DIR:"*)
    ;;
  *)
    echo "Warning: ${INSTALL_DIR} is not in PATH" >&2
    ;;
esac
