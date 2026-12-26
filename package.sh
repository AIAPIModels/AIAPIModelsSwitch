#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
app="$1"
out="$2"
mkdir -p "$app/Contents/Resources"
cp "$here/LICENSE" "$app/Contents/Resources/CC-Switch-LICENSE.txt"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" "$out"
unzip -tq "$out"
shasum -a 256 "$out"
