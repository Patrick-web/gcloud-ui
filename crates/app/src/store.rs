//! Settings on disk.

use cloud_core::settings::Settings;
use std::io::Write;
use std::path::{Path, PathBuf};

const FILE: &str = "settings.json";

/// Where settings live. A test endpoint gets its own folder, so trying things never touches real settings.
pub fn default_dir(home: &Path, testing: bool) -> PathBuf {
    let name = if testing { "gcloud-ui-test" } else { "gcloud-ui" };
    home.join("Library/Application Support").join(name)
}

/// Reads settings. A damaged file is set aside, never overwritten in silence.
pub fn load(dir: &Path) -> (Settings, Option<PathBuf>) {
    let path = dir.join(FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (Settings::default(), None);
    };
    match Settings::parse(&text) {
        Some(s) => (s, None),
        None => {
            let aside = dir.join("settings.damaged.json");
            let moved = std::fs::rename(&path, &aside).is_ok();
            (Settings::default(), moved.then_some(aside))
        }
    }
}

/// Writes to a new file first, so a crash cannot leave half a file behind.
pub fn save(dir: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    let temporary = dir.join(format!("{FILE}.new"));
    let mut file = std::fs::File::create(&temporary)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&text)?;
    file.sync_all()?;
    std::fs::rename(temporary, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_are_private() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings::default();
        s.visit("some-project");
        save(dir.path(), &s).unwrap();
        assert_eq!(load(dir.path()), (s, None));
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(FILE)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), "{\"favourites\": [").unwrap();
        let (s, aside) = load(dir.path());
        assert_eq!(s, Settings::default());
        assert_eq!(std::fs::read_to_string(aside.unwrap()).unwrap(), "{\"favourites\": [");
        assert_eq!(load(dir.path()).1, None);
    }

    #[test]
    fn a_first_start_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(&dir.path().join("missing")), (Settings::default(), None));
    }
}
