#!/bin/sh
# Builds dist/Maths.app. The app and the `maths` command are one program under two names.
# It is signed for this Mac only, and nothing is installed.
#
# app/build.sh <program> <app> puts an app around a program that is built already, for the tests.
# It has a name of its own, so that macOS never takes it for the installed one.
set -eu
cd "$(dirname "$0")/.."
[ $# = 2 ] || cargo build --release
program=${1:-target/release/maths} app=${2:-dist/Maths.app}
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Helpers" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/Maths"
ln -s ../MacOS/Maths "$app/Contents/Helpers/maths"
cp "app/Info.plist" "$app/Contents/Info.plist"
[ $# = 0 ] || plutil -replace CFBundleIdentifier -string maths.test "$app/Contents/Info.plist"
cp "app/Maths.icns" "$app/Contents/Resources/Maths.icns"
codesign --force --sign "${MATHS_SIGN_IDENTITY:--}" "$app"
echo "$app"
