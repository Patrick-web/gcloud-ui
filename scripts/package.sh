#!/usr/bin/env bash
# Builds "GCloud UI.app" and a .dmg of it in dist/.
#
#   scripts/package.sh            a release build that updates itself
#   LOCAL=1 scripts/package.sh    the app only, for this Mac, without updates (scripts/bundle.sh)
#
# Signing:
# - With a "Developer ID Application" certificate in the keychain, the app and the
#   .dmg are signed with it (hardened runtime, secure timestamp).
# - With NOTARY_PROFILE set too (default "gcloud-ui"), both are notarised by Apple and
#   stapled, so they open on any Mac with no warning.
# - NOTARY_KEYCHAIN names the keychain file holding that profile (GitHub builds).
# - PROGRAM=<file> packages a program that is already built, instead of building it.
# - REQUIRE_NOTARISED=1 stops when it can't be notarised (releases: the app's updater
#   refuses a Mac download that isn't signed by our team).
# - Without a certificate it falls back to an ad hoc signature (this Mac only).
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
# TARGET=x86_64-apple-darwin builds for Intel Macs from an Apple Silicon one.
target=${TARGET:-}
arch=${target%%-*}
arch=${arch:-$(uname -m)}
[[ $arch == aarch64 ]] && arch=arm64
dist=dist
[[ -n ${LOCAL:-} ]] && dist=target
app="$dist/GCloud UI.app"
dmg="$dist/GCloudUI-${version}-macos-${arch}.dmg"

export MACOSX_DEPLOYMENT_TARGET=13.0
[[ -z ${LOCAL:-} ]] && export GCLOUD_UI_UPDATES=1

if [[ -n ${PROGRAM:-} ]]; then
  bin=$PROGRAM
elif [[ -n $target ]]; then
  cargo build --release --locked -p gcloud-ui --target "$target"
  bin=target/$target/release/gcloud-ui
else
  cargo build --release --locked -p gcloud-ui
  bin=target/release/gcloud-ui
fi

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/gcloud-ui"
chmod 755 "$app/Contents/MacOS/gcloud-ui" # GitHub artifacts lose it
cp crates/app/assets/icon/icon.icns "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/"
# The signing job runs no build tools: the file then comes with the programs.
if [[ -n ${NOTICES:-} ]]; then
  cp "$NOTICES" "$app/Contents/Resources/THIRD-PARTY.txt"
elif [[ -z ${LOCAL:-} ]]; then
  python3 scripts/notices.py "$app/Contents/Resources/THIRD-PARTY.txt"
fi

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>GCloud UI</string>
  <key>CFBundleDisplayName</key><string>GCloud UI</string>
  <key>CFBundleIdentifier</key><string>io.github.patrick-web.gcloud-ui</string>
  <key>CFBundleExecutable</key><string>gcloud-ui</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"

if [[ -n ${LOCAL:-} ]]; then
  codesign --force --sign - "$app"
  echo "made $app"
  exit 0
fi

identity=${SIGN_ID:-$(security find-identity -v -p codesigning |
  sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -1)}
notary=(--keychain-profile "${NOTARY_PROFILE:-gcloud-ui}")
[[ -n ${NOTARY_KEYCHAIN:-} ]] && notary+=(--keychain "$NOTARY_KEYCHAIN")
notarise=false
if [[ -n $identity ]] && xcrun notarytool history "${notary[@]}" >/dev/null 2>&1; then
  notarise=true
fi
if [[ ${REQUIRE_NOTARISED:-} == 1 ]] && ! $notarise; then
  echo "This build must be notarised, but the certificate or Apple login is missing" >&2
  exit 1
fi

notarise_file() {
  echo "Notarising $1 (a few minutes)…"
  xcrun notarytool submit "$1" "${notary[@]}" --wait
}

if [[ -n $identity ]]; then
  echo "Signing with: $identity"
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
else
  echo "No Developer ID certificate: signing ad hoc (this Mac only)"
  codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"

if $notarise; then
  ditto -c -k --keepParent "$app" "$dist/notarise.zip"
  notarise_file "$dist/notarise.zip"
  rm "$dist/notarise.zip"
  xcrun stapler staple "$app"
fi

# A disk image to drag into Applications.
rm -f "$dmg"
stage=$(mktemp -d)
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
# On GitHub's Macs this now and then fails with "Resource busy", so it is tried again.
for attempt in 1 2 3 4 5; do
  hdiutil create -volname "GCloud UI ${version}" -srcfolder "$stage" -ov -format UDZO "$dmg" && break
  [[ $attempt == 5 ]] && exit 1
  sleep 10
done
rm -rf "$stage"
if [[ -n $identity ]]; then
  codesign --force --timestamp --sign "$identity" "$dmg"
fi
if $notarise; then
  notarise_file "$dmg"
  xcrun stapler staple "$dmg"
  spctl --assess --type open --context context:primary-signature -v "$dmg"
fi

echo "Built $dmg ($(du -sh "$dmg" | cut -f1)). Notarised: $notarise"
