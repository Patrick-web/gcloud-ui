# Releasing

## Once

Run `scripts/release-secrets.sh`. It asks for the Mac certificate and an Apple password, and stores them, with the update key, as secrets that only version tags can read.

Keep a backup of `~/.config/gcloud-ui-release/minisign.key`. Without it, installed copies can't be updated.

## Each release

1. Set the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and write `docs/releases/v<version>.md`. The app shows these notes after it updates.
2. Commit and push.
3. To rehearse: `gh workflow run Release`. It builds everything and signs the index with a key made for that run.
4. `git tag v<version> && git push origin v<version>`.
5. Approve the signing on the run's page when GitHub asks (it asks before the Mac signing, and again before the update list).

Don't mark a release as a pre-release: the app looks for the latest release, and that leaves pre-releases out.

## Trying a build on this Mac

`zsh scripts/bundle.sh` makes `target/GCloud UI.app`. It does not update itself.

## How the workflow keeps the keys safe

- Tag builds restore no cache.
- The signing tool is built in a job that holds nothing, and is run only if its fingerprint matches the one that job gave.
- The job with the update key builds nothing and can't write to the repository; the job that publishes has no key.
