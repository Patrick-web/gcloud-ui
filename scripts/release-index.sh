#!/usr/bin/env bash
# Writes what the app's updater reads next to the downloads in a folder: a signature
# for each one, SHA256SUMS, and latest.json with its signature.
#
#   scripts/release-index.sh <folder> <version>
#
# SIGNING_KEY_FILE is the secret key (default ~/.config/gcloud-ui-release/minisign.key).
# PUBLIC_KEY is the key to check against (default: the one built into the app).
# Signs with rsign (cargo install rsign2), which wrote the key. Each signature names
# the version and the file, so an old download can't be passed off as a new one.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$1"
version=$2
repo=https://github.com/Patrick-web/gcloud-ui
base=$repo/releases/download/v$version
key=${SIGNING_KEY_FILE:-$HOME/.config/gcloud-ui-release/minisign.key}
public=${PUBLIC_KEY:-$(sed -n 's/^const PUBLIC_KEY: &str = "\(.*\)";$/\1/p' "$root/crates/app/src/updates/releases.rs")}
notes="$root/docs/releases/v$version.md"
[[ -n $public ]] || { echo "No public key" >&2; exit 1; }
[[ -f $notes ]] || { echo "No release notes at docs/releases/v$version.md" >&2; exit 1; }

sum() { shasum -a 256 "$@"; }

sign() {
  rsign sign -W -s "$key" -x "$1.minisig" -t "version:$version file:$1" "$1" >/dev/null
  # Fails the release if the key isn't the one built into the app.
  rsign verify -q -P "$public" -x "$1.minisig" "$1"
}

# File name ending, then the system, processor and format the app asks for.
assets='[]'
add() {
  local name="GCloudUI-$version-$1"
  [[ -f $name ]] || { echo "missing: $name" >&2; exit 1; }
  sign "$name"
  assets=$(jq --arg name "$name" --arg url "$base/$name" --arg os "$2" --arg arch "$3" \
    --arg format "$4" --argjson size "$(wc -c <"$name")" \
    --arg sha "$(sum "$name" | cut -d' ' -f1)" \
    '. + [{name: $name, url: $url, os: $os, arch: $arch, format: $format, size: $size,
           sha256: $sha, signature_url: ($url + ".minisig")}]' <<<"$assets")
}
add macos-arm64.dmg macos aarch64 dmg
add macos-x86_64.dmg macos x86_64 dmg
add windows-x86_64.exe windows x86_64 exe
add linux-x86_64.tar.gz linux x86_64 tar.gz
add linux-x86_64.AppImage linux x86_64 appimage

sum $(ls | grep '^GCloudUI-' | grep -v '\.minisig$') > SHA256SUMS
jq -n --arg version "$version" --argjson assets "$assets" --rawfile notes "$notes" \
  --arg page "$repo/releases/tag/v$version" \
  '{schema_version: 1, app_id: "io.github.patrick-web.gcloud-ui", version: $version,
    notes: $notes, release_url: $page, assets: $assets}' > latest.json
sign latest.json
echo "Signed $(jq '.assets | length' latest.json) downloads for $version"
