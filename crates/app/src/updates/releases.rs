//! New versions from the releases of the project on GitHub.

use super::{Found, Problem, Updater};
use gpui_kit::App;
use gpui_updater_core::{
    CodeSigning, EngineConfig, Error, ErrorKind, Release, StaticManifestSource, UpdateEngine, Verification, Version,
    VersionBinding,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The list of the newest downloads. Each release writes its own.
const FEED: &str = "https://github.com/Patrick-web/gcloud-ui/releases/latest/download/latest.json";
/// The public half of the key that signs every download: the second line of `assets/update-key.pub`.
const PUBLIC_KEY: &str = "RWSMXDv8x4m7Rtvc+rCmY78kKQHmsfeyJA9blRG33XowpZI4qrFuoE29";
/// Who a Mac build must be signed by.
const TEAM: &str = "Q79K8A6H7U";

struct Releases {
    engine: UpdateEngine<StaticManifestSource>,
    found: Mutex<Option<Release>>,
    installed: Mutex<Option<PathBuf>>,
}

/// Where a packaged build looks. `None` for a build from the source, which has nothing to replace:
/// only the release workflow sets `GCLOUD_UI_UPDATES`.
pub fn releases() -> Option<Arc<dyn Updater>> {
    if option_env!("GCLOUD_UI_UPDATES") != Some("1") {
        return None;
    }
    let version = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    let source = StaticManifestSource::new(FEED)
        .minisign_public_key(PUBLIC_KEY)
        .os(std::env::consts::OS)
        .arch(std::env::consts::ARCH)
        .format(this_format()?);
    let config = EngineConfig::new(version)
        .minisign_public_key(PUBLIC_KEY)
        .verification(Verification::Strict)
        .version_binding(VersionBinding::Required)
        .code_signing(CodeSigning::TeamId(TEAM.into()));
    let engine = UpdateEngine::new(source, config);
    engine.remove_leftovers();
    Some(Arc::new(Releases {
        engine,
        found: Mutex::new(None),
        installed: Mutex::new(None),
    }))
}

fn this_format() -> Option<&'static str> {
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let exe = std::env::current_exe().ok()?;
    Some(format(std::env::consts::OS, appdir.as_deref(), &exe))
}

/// Which of a system's downloads replaces this copy. Linux has two, and a copy keeps its kind.
fn format(os: &str, appdir: Option<&Path>, exe: &Path) -> &'static str {
    match os {
        "macos" => "dmg",
        "windows" => "exe",
        _ if appdir.is_some_and(|dir| exe.starts_with(dir)) => "appimage",
        _ => "tar.gz",
    }
}

fn problem(error: Error) -> Problem {
    match error.kind() {
        ErrorKind::Permission => {
            Problem::Blocked("You don't have permission to change the folder the app is in.".into())
        }
        ErrorKind::Location => Problem::Blocked(
            cloud_core::platform::on_mac(
                "Move the app to the Applications folder, then check again.",
                "The app is in a folder that can't be changed.",
            )
            .into(),
        ),
        ErrorKind::Network | ErrorKind::Cancelled => Problem::Failed("GitHub could not be reached.".into()),
        _ => Problem::Failed(cloud_core::format::sentence(&error.to_string())),
    }
}

fn kept<T>(held: &Mutex<Option<T>>) -> std::sync::MutexGuard<'_, Option<T>> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Updater for Releases {
    fn check(&self) -> Result<Option<Found>, Problem> {
        let release = self.engine.check().map_err(problem)?;
        let found = release.as_ref().map(|r| Found {
            version: r.version.to_string(),
            notes: r.notes.clone().unwrap_or_default(),
        });
        *kept(&self.found) = release;
        Ok(found)
    }

    fn install(&self, progress: &mut dyn FnMut(u8)) -> Result<(), Problem> {
        let Some(release) = kept(&self.found).clone() else {
            return Err(Problem::Failed("Check for the new version again.".into()));
        };
        let size = release.asset.size;
        let artifact = self
            .engine
            .download(&release, |done, total| {
                let total = total.unwrap_or(size).max(1);
                // 100 is kept for when it is in place.
                progress((done.saturating_mul(100) / total).min(99) as u8);
            })
            .map_err(problem)?;
        let installed = self.engine.install(&artifact).map_err(problem)?;
        *kept(&self.installed) = installed.restart_path.clone();
        Ok(())
    }

    fn restart(&self, cx: &mut App) {
        if let Some(path) = kept(&self.installed).clone() {
            cx.set_restart_path(path);
        }
        cx.restart();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linux has two downloads. A copy that takes the other one would be replaced by the wrong
    /// kind of file.
    #[test]
    fn a_copy_takes_the_download_of_its_own_kind() {
        let mounted = Path::new("/tmp/.mount_GCloudUI/usr/bin/gcloud-ui");
        let unpacked = Path::new("/home/ada/GCloudUI/gcloud-ui");
        let appdir = Some(Path::new("/tmp/.mount_GCloudUI"));
        assert_eq!(format("linux", appdir, mounted), "appimage");
        assert_eq!(format("linux", None, unpacked), "tar.gz");
        // Started from a terminal that is itself an AppImage: its variables are not ours.
        assert_eq!(format("linux", appdir, unpacked), "tar.gz");
        assert_eq!(format("macos", None, unpacked), "dmg");
        assert_eq!(format("windows", None, unpacked), "exe");
    }

    /// A key that the verifier can't read, or one that doesn't match the signing key, would leave every
    /// copy of the app without updates for good. The fixture is signed with the release key.
    #[test]
    fn what_the_release_key_signs_is_accepted() {
        let key = minisign_verify::PublicKey::from_base64(PUBLIC_KEY).expect("a key that can be read");
        let signature = include_str!("../../tests/fixtures/update.txt.minisig");
        let signature = minisign_verify::Signature::decode(signature).expect("a signature that can be read");
        let signed = include_bytes!("../../tests/fixtures/update.txt");
        key.verify(signed, &signature, false)
            .expect("signed by the release key");
        assert!(key.verify(b"something else", &signature, false).is_err());
        assert!(include_str!("../../../../assets/update-key.pub").contains(PUBLIC_KEY));
    }
}
