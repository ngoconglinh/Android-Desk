#!/bin/sh
# Gộp thành "DroidDesk Studio.app" và .dmg (chạy trên Mac).
# Dùng: sh pack_mac.sh <thư mục có droiddesk-studio, droiddesk, tinydroid (thành colidroid trong gói), image/, adb/adb> <phiên bản> <dmg ra>
set -e
d=$1; v=$2; out=$3
w=$(mktemp -d); app="$w/dmg/DroidDesk Studio.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
mkdir "$w/s"; cp "$d/tinydroid" "$w/s/colidroid"; cp -R "$d/droiddesk" "$d/adb" "$d/image" "$w/s/"
(cd "$w/s" && zip -qry9 "$w/pack.zip" colidroid droiddesk adb image)
cp "$w/pack.zip" "$app/Contents/Resources/pack.zip"
shasum -a 256 "$w/pack.zip" | cut -d' ' -f1 | tr -d '\n' > "$app/Contents/Resources/pack.id"
cp "$d/droiddesk-studio" "$app/Contents/MacOS/"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>DroidDesk Studio</string>
<key>CFBundleDisplayName</key><string>DroidDesk Studio</string>
<key>CFBundleIdentifier</key><string>io.github.ngoconglinh.droiddesk</string>
<key>CFBundleExecutable</key><string>droiddesk-studio</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$v</string>
<key>CFBundleVersion</key><string>$v</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --deep -s - "$app"
ln -s /Applications "$w/dmg/Applications"
rm -f "$out"
hdiutil create -quiet -volname "DroidDesk Studio" -srcfolder "$w/dmg" -ov -format UDZO "$out"
rm -rf "$w"
echo "$out"
