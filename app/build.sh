#!/bin/sh
# Builds dist/Maths.app. The app and the `maths` command are one program under two names.
# It is signed for this Mac only, and nothing is installed.
#
# app/build.sh <program> <app> puts an app around a quick build that is there already, for the
# tests. It has a name of its own, so that macOS never takes it for the installed one.
set -eu
cd "$(dirname "$0")/.."
[ $# = 2 ] || cargo build --release
program=${1:-target/release/maths} app=${2:-dist/Maths.app}
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Helpers" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/Maths"
ln -s ../MacOS/Maths "$app/Contents/Helpers/maths"
cp app/Info.plist "$app/Contents/Info.plist"
if [ $# = 2 ]; then
    plutil -replace CFBundleIdentifier -string maths.test "$app/Contents/Info.plist"
    # The finished build links none of these, and the app loads them itself. A quick build has
    # them from the start, which would hide one that is forgotten. So others take their places.
    frameworks=/System/Library/Frameworks
    install_name_tool \
        -change $frameworks/AppKit.framework/Versions/C/AppKit /usr/lib/libz.1.dylib \
        -change $frameworks/Foundation.framework/Versions/C/Foundation /usr/lib/libbz2.1.0.dylib \
        -change $frameworks/CoreFoundation.framework/Versions/A/CoreFoundation /usr/lib/libiconv.2.dylib \
        "$app/Contents/MacOS/Maths"
fi
cp app/Maths.icns "$app/Contents/Resources/Maths.icns"
codesign --force --sign "${MATHS_SIGN_IDENTITY:--}" "$app"
echo "$app"
