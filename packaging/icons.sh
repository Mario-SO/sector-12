#!/bin/sh
# Draw the icon again, and make the files that macOS and Windows want from it. Needs a Mac.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
swift icon.swift "$work/icon.png"
set=$work/icon.iconset
mkdir "$set"
for size in 16 32 128 256 512; do
    sips -z $size $size "$work/icon.png" --out "$set/icon_${size}x$size.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$work/icon.png" --out "$set/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$set" -o icon.icns
cp "$set/icon_256x256.png" icon.png
# An .ico file is a list of pictures. Windows reads PNG in it.
python3 - "$set" icon.ico <<'PY'
import struct, sys
folder, out = sys.argv[1:]
names = {16: "16x16", 32: "32x32", 64: "32x32@2x", 256: "256x256"}
pictures = [(size, open(f"{folder}/icon_{name}.png", "rb").read()) for size, name in names.items()]
head, body = struct.pack("<3H", 0, 1, len(pictures)), b""
start = len(head) + 16 * len(pictures)
for size, data in pictures:
    head += struct.pack("<4B2H2I", size % 256, size % 256, 0, 0, 1, 32, len(data), start + len(body))
    body += data
open(out, "wb").write(head + body)
PY
rm -r "$work"
