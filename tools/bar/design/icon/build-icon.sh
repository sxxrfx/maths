#!/bin/sh
# Renders the app icon at every size macOS asks for and packs it into Resources/AppIcon.icns.
set -eu
cd "$(dirname "$0")"
work="$(mktemp -d)"
swiftc -O make-icon.swift -o "$work/make-icon"
set=$work/AppIcon.iconset
mkdir -p "$set"
for size in 16 32 128 256 512; do
    "$work/make-icon" "$set/icon_${size}x${size}.png" ring "$size" >/dev/null
    "$work/make-icon" "$set/icon_${size}x${size}@2x.png" ring "$((size * 2))" >/dev/null
done
mkdir -p ../../Resources
iconutil -c icns "$set" -o ../../Resources/AppIcon.icns
cp "$set/icon_512x512@2x.png" icon-1024.png
rm -rf "$work"
echo "wrote Resources/AppIcon.icns"
