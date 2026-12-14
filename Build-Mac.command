#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null || ! xcode-select -p >/dev/null 2>&1; then
  echo "请先安装 Rust 和 Xcode Command Line Tools，详见 README.md"
  exit 1
fi
cargo build --release --locked
version=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
app="$PWD/dist/Mist.app"
cargo run --locked --example icons
mkdir -p "$app/Contents/Resources"
iconutil -c icns target/Mist.iconset -o "$app/Contents/Resources/Mist.icns"
mkdir -p "$app/Contents/MacOS"
cp target/release/mist-note "$app/Contents/MacOS/Mist"
cp target/release/mist-mcp "$app/Contents/MacOS/mist-mcp"
codesign --force --sign - "$app/Contents/MacOS/mist-mcp"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIconFile</key><string>Mist</string>
<key>CFBundleName</key><string>Mist</string>
<key>CFBundleDisplayName</key><string>雾笺</string>
<key>CFBundleIdentifier</key><string>app.mistnote.desktop</string>
<key>CFBundleExecutable</key><string>Mist</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
echo "已构建 $app"
codesign --verify --strict "$app"
if [[ "${CI:-}" != "true" ]]; then open "$app"; fi
