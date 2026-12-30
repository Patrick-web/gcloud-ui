//! Settings on disk.

use cloud_core::copies::Copies;
use cloud_core::settings::Settings;
use std::io::Write;
use std::path::{Path, PathBuf};

const FILE: &str = "settings.json";
const COPIES: &str = "copies.json";

/// Where settings live. A test endpoint gets its own folder, so trying things never touches real settings.
pub fn default_dir(home: &Path, testing: bool) -> PathBuf {
    let name = if testing { "gcloud-ui-test" } else { "gcloud-ui" };
    data_root(home, |v| std::env::var_os(v)).join(name)
}

/// Where each system expects an app to keep its files.
fn data_root(home: &Path, get: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        get("APPDATA").map_or_else(|| home.join("AppData/Roaming"), PathBuf::from)
    } else {
        get("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"))
    }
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

/// Reads the copies. What of the file can't be read is kept beside it, under the name returned.
pub fn load_copies(dir: &Path) -> (Copies, Option<PathBuf>) {
    let path = dir.join(COPIES);
    let Ok(text) = std::fs::read(&path) else {
        return (Copies::default(), None);
    };
    let read = Copies::read(&text);
    if let Some((copies, true)) = &read {
        return (copies.clone(), None);
    }
    // The first name that is free: an earlier damaged file is not written over.
    let free = (1..100).map(|n| match n {
        1 => dir.join("copies.damaged.json"),
        n => dir.join(format!("copies.damaged-{n}.json")),
    });
    let aside = free.into_iter().find(|p| !p.exists());
    let aside = aside.filter(|aside| std::fs::copy(&path, aside).is_ok());
    (read.map(|(copies, _)| copies).unwrap_or_default(), aside)
}

pub fn save(dir: &Path, settings: &Settings) -> std::io::Result<()> {
    write(dir, FILE, settings)
}

pub fn save_copies(dir: &Path, copies: &Copies) -> std::io::Result<()> {
    write(dir, COPIES, copies)
}

/// Writes to a new file first, so a crash cannot leave half a file behind. Only the user can read it.
fn write<T: serde::Serialize>(dir: &Path, name: &str, what: &T) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_vec_pretty(what).map_err(std::io::Error::other)?;
    let temporary = dir.join(format!("{name}.new"));
    let mut file = std::fs::File::create(&temporary)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&text)?;
    file.sync_all()?;
    std::fs::rename(temporary, dir.join(name))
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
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
