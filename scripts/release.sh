#!/usr/bin/env bash
# Publishes the release of the version in Cargo.toml, from this Mac.
#
#   scripts/release.sh             after pushing the tag and GitHub has built it
#   DRY_RUN=1 scripts/release.sh   everything but publishing, to rehearse
#
# GitHub builds Linux and Windows. This Mac builds, signs and notarises the two Mac apps,
# signs the list the updater reads, and publishes. See docs/releasing.md.
set -euo pipefail
cd "$(dirname "$0")/.."

repo=Patrick-web/gcloud-ui
version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
tag=v$version
commit=$(git rev-parse HEAD)
dry=${DRY_RUN:-}
fail() { echo "$*" >&2; exit 1; }

# What is published must be what is in Git.
[[ -z $(git status --porcelain) ]] || fail "There are uncommitted changes."
[[ -f docs/releases/$tag.md ]] || fail "No release notes at docs/releases/$tag.md"
if [[ -z $dry ]]; then
  [[ $(git rev-parse -q --verify "$tag^{commit}") == "$commit" ]] || fail "The tag $tag is not on this commit."
  git ls-remote --tags origin "$tag" "$tag^{}" | grep -q "^$commit" || fail "Push the tag first: git push origin $tag"
  ! gh release view "$tag" -R "$repo" >/dev/null 2>&1 || fail "$tag is already published."
  xcrun notarytool history --keychain-profile "${NOTARY_PROFILE:-gcloud-ui}" >/dev/null 2>&1 ||
    fail "No Apple notarisation login. See \"Once\" in docs/releasing.md."
fi

# The tool that wrote the update key, kept inside the project.
[[ -x target/signer/bin/rsign ]] || cargo install rsign2 --version 0.6.3 --locked --root target/signer
PATH=$PWD/target/signer/bin:$PATH

# A release takes only the build of the pushed tag, which uses no cache.
wanted='select(.conclusion == "success")'
[[ -n $dry ]] || wanted="$wanted | select(.event == \"push\" and .headBranch == \"$tag\")"
run=$(gh run list -R "$repo" --workflow release.yml --commit "$commit" \
  --json databaseId,conclusion,event,headBranch -q "[.[] | $wanted][0].databaseId // empty")
[[ -n $run ]] || fail "GitHub has no finished build of this commit. Wait for it, or see its errors."

work=$(mktemp -d)
out=$work/out
mkdir "$out"
for system in Linux Windows; do
  gh run download "$run" -R "$repo" -n "$system" -D "$out"
done

# A program keeps the paths of the files it was built from: without this, the name of
# whoever built it would be published with it.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  rm -f dist/*.dmg
  TARGET=$target REQUIRE_NOTARISED=$([[ -n $dry ]] || echo 1) scripts/package.sh
  mv dist/*.dmg "$out/"
  ! grep -qaF "$HOME/" "target/$target/release/gcloud-ui" || fail "The $target program names your home folder."
done

if [[ -n $dry ]]; then
  # A key made for this run: the real one is not touched.
  rsign generate -W -f -p "$work/test.pub" -s "$work/test.key" >/dev/null
  SIGNING_KEY_FILE=$work/test.key PUBLIC_KEY=$(tail -1 "$work/test.pub") scripts/release-index.sh "$out" "$version"
  echo "Rehearsed $version. Nothing was published. The files are in $out"
  exit 0
fi

scripts/release-index.sh "$out" "$version"
gh release create "$tag" "$out"/* -R "$repo" --verify-tag \
  --title "GCloud UI $version (alpha)" --notes-file "docs/releases/$tag.md"
echo "Published $tag"
