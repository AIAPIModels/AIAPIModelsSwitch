#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
app="$1"
out="$2"
# Verify the bundle uses the centered macOS artwork before signing.
cmp "$here/src-tauri/icons/icon.icns" "$app/Contents/Resources/icon.icns"
mkdir -p "$app/Contents/Resources"
cp "$here/LICENSE" "$app/Contents/Resources/CC-Switch-LICENSE.txt"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" "$out"
unzip -tq "$out"
shasum -a 256 "$out"
