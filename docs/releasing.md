# Releasing

GitHub builds Linux and Windows. The maintainer's Mac builds, signs and notarises the two Mac apps, signs the list the updater reads, and publishes. No key or Apple password is stored on GitHub.

## Once

On the Mac you release from:

1. A "Developer ID Application" certificate in the keychain.
2. The update key at `~/.config/gcloud-ui-release/minisign.key`. **Keep a backup.** Without it, installed copies can't be updated.
3. The Apple login for notarisation. Make an app-specific password at account.apple.com, then run this yourself; it asks for your Apple Account email and that password:

       xcrun notarytool store-credentials gcloud-ui --team-id Q79K8A6H7U

4. `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, `brew install jq` and `gh auth login`.

## Each release

1. Set the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and write `docs/releases/v<version>.md`. The app shows these notes after it updates.
2. Commit and push.
3. To rehearse: `gh workflow run Release`, wait for it, then `DRY_RUN=1 scripts/release.sh`. It does everything but publishing, and signs the list with a key made for that run.
4. `git tag v<version> && git push origin v<version>`, and wait for GitHub to build the tag.
5. `scripts/release.sh`.

Don't mark a release as a pre-release: the app looks for the latest release, and that leaves pre-releases out.

## Trying a build on this Mac

`zsh scripts/bundle.sh` makes `target/GCloud UI.app`. It does not update itself.
