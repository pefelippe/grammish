#!/usr/bin/env bash
# Fetches the pinned llama.cpp build the app runs the model with, checks its
# SHA-256, and puts llama-server and its libraries in src-tauri/llama/, which
# the installer ships as resources. Run before `tauri build` or `tauri dev`.
#
#   scripts/fetch-llama.sh [windows|linux|macos-arm64|macos-x64]
set -euo pipefail

BUILD=b13007
case "${1:-}" in
  "") case "$(uname -s)" in
        MINGW*|MSYS*|CYGWIN*) TARGET=windows ;;
        Darwin) [ "$(uname -m)" = arm64 ] && TARGET=macos-arm64 || TARGET=macos-x64 ;;
        *) TARGET=linux ;;
      esac ;;
  *) TARGET=$1 ;;
esac

case $TARGET in
  windows)     ASSET=llama-$BUILD-bin-win-cpu-x64.zip;       SHA=ccabb7900ef842f72679b64845596c9fe67f17e6a3881c820bee56c58991ad26 ;;
  linux)       ASSET=llama-$BUILD-bin-ubuntu-x64.tar.gz;     SHA=c6b8e8aae5298804cb811eee195a4424464351ad2fa172eecf504a0da86fd7f1 ;;
  macos-arm64) ASSET=llama-$BUILD-bin-macos-arm64.tar.gz;    SHA=0b1f700ab0f40d4f147078c601a772503c4b70c02e93bff38b697917c6bbb60d ;;
  macos-x64)   ASSET=llama-$BUILD-bin-macos-x64.tar.gz;      SHA=4134c6a57a80dedef50fb1f8e0dbd38f21253dd30b52dfe20ce272b29b78ff79 ;;
  *) echo "unknown target $TARGET" >&2; exit 2 ;;
esac

DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/llama"
if [ -f "$DEST/.build" ] && [ "$(cat "$DEST/.build")" = "$BUILD-$TARGET" ]; then
  echo "llama.cpp $BUILD ($TARGET) already in $DEST"
  exit 0
fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
curl -sSfL -o "$WORK/$ASSET" "https://github.com/ggml-org/llama.cpp/releases/download/$BUILD/$ASSET"
GOT=$( (sha256sum "$WORK/$ASSET" 2>/dev/null || shasum -a 256 "$WORK/$ASSET") | cut -d' ' -f1)
if [ "$GOT" != "$SHA" ]; then
  echo "checksum mismatch for $ASSET: $GOT" >&2
  exit 1
fi

mkdir -p "$WORK/x"
case $ASSET in
  *.zip) if command -v unzip > /dev/null; then (cd "$WORK/x" && unzip -q "../$ASSET")
         else powershell -NoProfile -Command "Expand-Archive -Path '$(cygpath -w "$WORK/$ASSET" 2>/dev/null || echo "$WORK/$ASSET")' -DestinationPath '$(cygpath -w "$WORK/x" 2>/dev/null || echo "$WORK/x")'"; fi ;;
  *) tar -xzf "$WORK/$ASSET" -C "$WORK/x" ;;
esac

rm -rf "$DEST"
mkdir -p "$DEST"
SERVER=$(find "$WORK/x" -type f \( -name llama-server -o -name llama-server.exe \) | head -1)
SRC=$(dirname "$SERVER")
cp "$SERVER" "$DEST/"
# The server's libraries: everything shared next to it, not the other tools.
find "$SRC" -maxdepth 1 \( -name '*.dll' -o -name '*.so*' -o -name '*.dylib' \) \
  ! -name '*-impl.*' -exec cp -P {} "$DEST/" \;
find "$SRC" -maxdepth 1 -name '*server-impl.*' -exec cp -P {} "$DEST/" \;
find "$WORK/x" -maxdepth 2 -iname 'LICENSE*' -exec cp {} "$DEST/LICENSE-llama.cpp" \; -quit
echo "$BUILD-$TARGET" > "$DEST/.build"
echo "llama.cpp $BUILD ($TARGET) → $DEST: $(ls "$DEST" | wc -l) files"
