#!/bin/sh
# Builds every icon file of the client from the M-Assist symbol.
# Needs ImageMagick 7 (magick) and python3. Run from the repository root.
set -e
d=res/m-assist; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
$d/render.sh "$t/app.png"
$d/render.sh "$t/tray.png" tray
r() { magick "$t/app.png" -filter Lanczos -resize "$1x$1" "$2"; }
cp "$t/app.png" res/icon.png; cp "$t/app.png" res/mac-icon.png; cp "$t/app.png" $d/icon-1024.png
r 32 res/32x32.png; r 64 res/64x64.png; r 128 res/128x128.png; r 256 res/128x128@2x.png
for s in 16 24 32 48 64 128 256; do r $s "$t/i$s.png"; done
magick "$t"/i16.png "$t"/i32.png "$t"/i48.png "$t"/i64.png "$t"/i128.png res/icon.ico
magick "$t"/i16.png "$t"/i24.png "$t"/i32.png "$t"/i48.png "$t"/i64.png "$t"/i128.png "$t"/i256.png flutter/windows/runner/resources/app_icon.ico
magick "$t"/i16.png "$t"/i24.png "$t"/i32.png res/tray-icon.ico
magick "$t/tray.png" -resize 60x60 res/mac-tray-dark-x2.png
magick "$t/tray.png" -resize 48x48 res/mac-tray-light-x2.png
for s in 16 32 512; do r $s "$t/i$s.png"; done
# macOS .icns: list of (type, PNG) entries behind an 'icns' header.
python3 -I - "$t" flutter/macos/Runner/AppIcon.icns <<'PY'
import struct, sys, pathlib
t, out = pathlib.Path(sys.argv[1]), sys.argv[2]
parts = b""
for typ, f in [(b"icp4", "i16.png"), (b"icp5", "i32.png"), (b"ic07", "i128.png"),
               (b"ic08", "i256.png"), (b"ic09", "i512.png"), (b"ic10", "app.png")]:
    data = (t / f).read_bytes()
    parts += typ + struct.pack(">I", len(data) + 8) + data
open(out, "wb").write(b"icns" + struct.pack(">I", len(parts) + 8) + parts)
PY
for f in flutter/assets/icon.svg res/scalable.svg res/logo.svg; do cp $d/icon.svg "$f"; done
echo "icons done"
