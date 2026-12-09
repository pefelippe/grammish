#!/usr/bin/env bash
# Fetches the pinned whisper.cpp build the app transcribes meetings with,
# checks its SHA-256, and puts whisper-server and its libraries in
# src-tauri/whisper/, which the installer ships as resources. On macOS there
# is no prebuilt server, so it is built from the pinned source (needs cmake).
# Run before `tauri build` or `tauri dev`.
#
#   scripts/fetch-whisper.sh [windows|linux|macos]
set -euo pipefail

BUILD=b5907
case "${1:-}" in
  "") case "$(uname -s)" in
        MINGW*|MSYS*|CYGWIN*) TARGET=windows ;;
        Darwin) TARGET=macos ;;
        *) TARGET=linux ;;
      esac ;;
  macos-*) TARGET=macos ;;
  *) TARGET=$1 ;;
esac

case $TARGET in
  windows) URL=https://github.com/ggml-org/whisper.cpp/releases/download/$BUILD/whisper-bin-x64.zip;          SHA=ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b ;;
  linux)   URL=https://github.com/ggml-org/whisper.cpp/releases/download/$BUILD/whisper-bin-ubuntu-x64.tar.gz; SHA=a6199027fe5b4239c84171d2bca4c0ff44ec86a515494d5a39b237b212d429bd ;;
  macos)   URL=https://github.com/ggml-org/whisper.cpp/archive/refs/tags/$BUILD.tar.gz;                       SHA=6896da37782405144d9c26160d51bac9eca265dfe6b15c744b25342aa46fd56b ;;
  *) echo "unknown target $TARGET" >&2; exit 2 ;;
esac

DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/whisper"
if [ -f "$DEST/.build" ] && [ "$(cat "$DEST/.build")" = "$BUILD-$TARGET" ]; then
  echo "whisper.cpp $BUILD ($TARGET) already in $DEST"
  exit 0
fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
ASSET=$WORK/$(basename "$URL")
curl -sSfL -o "$ASSET" "$URL"
GOT=$( (sha256sum "$ASSET" 2>/dev/null || shasum -a 256 "$ASSET") | cut -d' ' -f1)
if [ "$GOT" != "$SHA" ]; then
  echo "checksum mismatch for $URL: $GOT" >&2
  exit 1
fi

mkdir -p "$WORK/x"
case $ASSET in
  *.zip) if command -v unzip > /dev/null; then (cd "$WORK/x" && unzip -q "$ASSET")
         else powershell -NoProfile -Command "Expand-Archive -Path '$(cygpath -w "$ASSET" 2>/dev/null || echo "$ASSET")' -DestinationPath '$(cygpath -w "$WORK/x" 2>/dev/null || echo "$WORK/x")'"; fi ;;
  *) tar -xzf "$ASSET" -C "$WORK/x" ;;
esac

rm -rf "$DEST"
mkdir -p "$DEST"
if [ "$TARGET" = macos ]; then
  SRC=$(find "$WORK/x" -maxdepth 1 -type d -name 'whisper.cpp-*' | head -1)
  # One static binary with Metal.
  cmake -S "$SRC" -B "$WORK/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
    -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_EXAMPLES=ON -DWHISPER_BUILD_SERVER=ON -DWHISPER_SDL2=OFF
  cmake --build "$WORK/build" --config Release --target whisper-server -j
  cp "$(find "$WORK/build" -type f -name whisper-server | head -1)" "$DEST/"
  cp "$SRC/LICENSE" "$DEST/LICENSE-whisper.cpp"
else
  SERVER=$(find "$WORK/x" -type f \( -name whisper-server -o -name whisper-server.exe \) | head -1)
  BIN=$(dirname "$SERVER")
  cp "$SERVER" "$DEST/"
  # The server's libraries: everything shared next to it.
  find "$BIN" -maxdepth 1 \( -name '*.dll' -o -name '*.so*' -o -name '*.dylib' \) ! -name 'SDL2*' -exec cp -P {} "$DEST/" \;
  curl -sSfL -o "$DEST/LICENSE-whisper.cpp" "https://raw.githubusercontent.com/ggml-org/whisper.cpp/$BUILD/LICENSE"
fi
echo "$BUILD-$TARGET" > "$DEST/.build"
echo "whisper.cpp $BUILD ($TARGET) → $DEST: $(ls "$DEST" | wc -l) files"
