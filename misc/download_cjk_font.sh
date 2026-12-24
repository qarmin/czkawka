#!/usr/bin/env bash
# Downloads Noto Sans CJK (SIL OFL) into the given directory (default tmp/cjk_font) and prints the path of the file.
# CI builds the apps with `--features bundled_cjk_font` and CZKAWKA_CJK_FONT set to that path (see docs/DECISIONS.md).
set -euo pipefail

DIR=${1:-tmp/cjk_font}
FILE=$DIR/NotoSansCJK-Regular.ttc
URL=https://github.com/notofonts/noto-cjk/raw/main/Sans/OTC/NotoSansCJK-Regular.ttc
SHA256=b76b0433203017ca80401b2ee0dd69350349871c4b19d504c34dbdd80541690a

sha_of() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

mkdir -p "$DIR"
if [ ! -f "$FILE" ] || [ "$(sha_of "$FILE")" != "$SHA256" ]; then
    curl -fL --retry 3 -o "$FILE" "$URL" >&2
fi
[ "$(sha_of "$FILE")" = "$SHA256" ] || { echo "checksum of $FILE differs from the pinned one" >&2; exit 1; }
realpath "$FILE" 2>/dev/null || echo "$PWD/$FILE"
