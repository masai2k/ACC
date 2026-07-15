#!/usr/bin/env bash
set -euo pipefail

APP_NAME="ACCServer"
BIN_NAME="acc_server_rust_ui"
BUNDLE_ID="com.mondodigitale.accserver"
VERSION="$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)"

cargo build --release

rm -rf dist
mkdir -p "dist/${APP_NAME}.app/Contents/MacOS"
mkdir -p "dist/${APP_NAME}.app/Contents/Resources"

cp "target/release/${BIN_NAME}" "dist/${APP_NAME}.app/Contents/MacOS/${APP_NAME}"
chmod +x "dist/${APP_NAME}.app/Contents/MacOS/${APP_NAME}"

cat > "dist/${APP_NAME}.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
 "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>ACC Server</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.15</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSScreenCaptureUsageDescription</key>
    <string>ACC Server cattura lo schermo per restituirlo tramite API.</string>
  </dict>
</plist>
PLIST

xattr -dr com.apple.quarantine "dist/${APP_NAME}.app" 2>/dev/null || true

echo "Creata dist/${APP_NAME}.app versione ${VERSION}"
