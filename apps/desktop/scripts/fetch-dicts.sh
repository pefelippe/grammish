#!/usr/bin/env bash
# Fetches the Hunspell dictionaries for spelling (en-US and pt-BR), pinned
# by SHA-256, into src-tauri/dicts/, which the installer ships. Each keeps
# its license file next to it.
#   en-US: dictionary-en 4.0.0 (SCOWL, MIT AND BSD)
#   pt-BR: dictionary-pt 4.0.0 (VERO, LGPL-3.0 OR MPL-2.0)
set -euo pipefail

DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/dicts"
STAMP="en-4.0.0 pt-4.0.0"
if [ -f "$DEST/.stamp" ] && [ "$(cat "$DEST/.stamp")" = "$STAMP" ]; then
  echo "dictionaries already in $DEST"
  exit 0
fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DEST"
fetch() { # npm-name sha target-name
  curl -sSfL -o "$WORK/$1.tgz" "https://registry.npmjs.org/dictionary-$1/-/dictionary-$1-4.0.0.tgz"
  GOT=$( (sha256sum "$WORK/$1.tgz" 2>/dev/null || shasum -a 256 "$WORK/$1.tgz") | cut -d' ' -f1)
  if [ "$GOT" != "$2" ]; then echo "checksum mismatch for dictionary-$1: $GOT" >&2; exit 1; fi
  mkdir -p "$WORK/$1" && tar -xzf "$WORK/$1.tgz" -C "$WORK/$1"
  cp "$WORK/$1/package/index.aff" "$DEST/$3.aff"
  cp "$WORK/$1/package/index.dic" "$DEST/$3.dic"
  cp "$WORK/$1/package/license" "$DEST/LICENSE-$3"
}
fetch en 160cba5e6c0230d43d70b0c929e498566ff2c3c4bcf840318d98ce28e31ee756 en_US
fetch pt 644a05af5c6d2c16eea1093c7ac4c14b45637170cf5b3dd1c07ae0f13256b54d pt_BR
echo "$STAMP" > "$DEST/.stamp"
echo "dictionaries → $DEST"
