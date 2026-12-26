#!/bin/zsh
# Builds "GCloud UI.app" in target/, with its icon. Nothing is installed.
setopt err_exit
cd "${0:A:h}/.."
cargo build -q --release -p gcloud-ui
app="target/GCloud UI.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
cp target/release/gcloud-ui "$app/MacOS/"
cp crates/app/assets/icon/icon.icns "$app/Resources/"
version=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "gcloud-ui"))')
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>GCloud UI</string>
  <key>CFBundleIdentifier</key><string>local.gcloud-ui</string>
  <key>CFBundleExecutable</key><string>gcloud-ui</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint -s "$app/Info.plist"
codesign --force --sign - "${app:h}"
echo "made ${app:h}"
