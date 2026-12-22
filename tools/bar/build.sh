#!/bin/sh
# Builds MathsBar.app and installs it in ~/Applications.
set -eu
cd "$(dirname "$0")"

swift build -c release
app="build/MathsBar.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp .build/release/MathsBar "$app/Contents/MacOS/MathsBar"
# The icon is drawn by design/icon/build-icon.sh; run it again after changing the drawing.
cp Resources/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
# DM Sans, the Ink theme's typeface, under the SIL Open Font License.
cp Resources/Fonts/DMSans.ttf Resources/Fonts/DMSans-OFL.txt "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>MathsBar</string>
    <key>CFBundleIdentifier</key><string>local.maths.bar</string>
    <key>CFBundleExecutable</key><string>MathsBar</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.2.0</string>
    <key>CFBundleVersion</key><string>2</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
</dict>
</plist>
PLIST
# macOS ties the Documents permission to the signature. An ad hoc one changes with
# every build, so it asks again each time; a certificate keeps the answer.
identity="${MATHS_SIGN_IDENTITY:-InfoTransfer Local Development}"
if security find-identity -p codesigning | grep -q "\"$identity\""; then
    codesign --force --sign "$identity" "$app"
else
    echo "no certificate named $identity: signing ad hoc, so macOS will ask for Documents access again"
    codesign --force --sign - "$app"
fi

mkdir -p "$HOME/Applications"
rm -rf "$HOME/Applications/MathsBar.app"
cp -R "$app" "$HOME/Applications/MathsBar.app"
echo "installed $HOME/Applications/MathsBar.app"
