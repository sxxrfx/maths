#!/bin/sh
# Builds dist/Maths.app: the menu bar app with the `maths` command inside it.
# It is signed for this Mac only, and nothing is installed.
set -eu
cd "$(dirname "$0")/.."
cargo build --release --bins
app=dist/Maths.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Helpers" "$app/Contents/Resources"
cp target/release/maths-app "$app/Contents/MacOS/Maths"
cp target/release/maths "$app/Contents/Helpers/maths"
cp app/Info.plist "$app/Contents/Info.plist"
cp app/Maths.icns "$app/Contents/Resources/Maths.icns"
codesign --force --sign "${MATHS_SIGN_IDENTITY:--}" "$app/Contents/Helpers/maths"
codesign --force --sign "${MATHS_SIGN_IDENTITY:--}" "$app"
echo "$app"
