//! Folders and files of this Mac that the user chooses.

use crate::state::AppState;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::{App, AppContext as _, PathPromptOptions, Task};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// `~/Downloads` as the path it means.
pub fn whole_path(text: &str) -> PathBuf {
    let path = Path::new(text.trim());
    match path.strip_prefix("~") {
        Ok(rest) => std::env::home_dir().unwrap_or_default().join(rest),
        Err(_) => path.to_path_buf(),
    }
}

/// The folder that was chosen last, as one would type it. The same for every tool.
pub fn downloads(cx: &App) -> String {
    let known = AppState::settings(cx).download_folder.clone();
    let known = known.filter(|f| whole_path(f).is_dir());
    // The driven app never writes among the user's own files.
    let private = std::env::var("GCLOUD_UI_DOWNLOADS").ok();
    known.or(private).unwrap_or_else(|| "~/Downloads".to_string())
}

pub fn remember_downloads(folder: &Path, cx: &mut App) {
    let text = folder.to_string_lossy().into_owned();
    AppState::edit_settings(cx, |s| s.download_folder = Some(text));
}

/// Asks with the dialog of the Mac. None when it was closed without an answer.
pub fn pick(
    files: bool,
    folders: bool,
    multiple: bool,
    action: &'static str,
    cx: &mut App,
) -> Task<Option<Vec<PathBuf>>> {
    // The driven app has no window for a dialog: a folder holds the answer.
    #[cfg(feature = "driver")]
    if let Some(folder) = std::env::var_os("GCLOUD_UI_PICK") {
        let folder = PathBuf::from(folder);
        let inside = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let answer = match files {
            true => inside.map(|e| e.path()).collect(),
            false => vec![folder],
        };
        return Task::ready(Some(answer));
    }
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files,
        directories: folders,
        multiple,
        prompt: Some(action.into()),
    });
    cx.background_spawn(async move { answer.await.ok()?.ok()? })
}

/// Writes a file that only its owner can read, for what may be private. Windows keeps other
/// users out of the user's own folders already.
pub fn write_private(path: &Path, value: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // A file that was there already keeps its old rights unless they are set again.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(value)
}

fn local(problem: impl std::fmt::Display) -> CloudError {
    CloudError::new(ErrorKind::Unexpected, problem.to_string())
}

/// The file while it is written. It gets its real name at the end, so half a file never looks
/// like a whole one, and a stopped export leaves nothing.
pub struct Unfinished {
    file: std::io::BufWriter<std::fs::File>,
    path: PathBuf,
    done: bool,
}

impl Unfinished {
    pub fn new(target: &Path) -> Result<Self, CloudError> {
        let mut path = target.as_os_str().to_owned();
        path.push(".part");
        let path = PathBuf::from(path);
        let file = std::fs::File::create(&path).map_err(|e| local(format!("{}: {e}", path.display())))?;
        Ok(Self {
            file: std::io::BufWriter::new(file),
            path,
            done: false,
        })
    }

    pub fn write(&mut self, text: &str) -> Result<(), CloudError> {
        self.file.write_all(text.as_bytes()).map_err(local)
    }

    pub fn finish(mut self, target: &Path) -> Result<PathBuf, CloudError> {
        self.file.flush().map_err(local)?;
        let target = free_name(target);
        std::fs::rename(&self.path, &target).map_err(local)?;
        self.done = true;
        Ok(target)
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.done {
            std::fs::remove_file(&self.path).ok();
        }
    }
}

/// `Orders.csv`, or `Orders 2.csv` when that is taken. Nothing is ever written over.
pub fn free_name(wanted: &Path) -> PathBuf {
    if !wanted.exists() {
        return wanted.to_path_buf();
    }
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let end = wanted
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| wanted.with_file_name(format!("{stem} {n}{end}")))
        .find(|p| !p.exists())
        .expect("some number is free")
}

/// Writes a whole file, and says which name it got.
pub fn save(target: &Path, text: &str) -> Result<PathBuf, CloudError> {
    let mut file = Unfinished::new(target)?;
    file.write(text)?;
    file.finish(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        let dir = tempfile::tempdir().unwrap();
        let wanted = dir.path().join("Orders.csv");
        assert_eq!(free_name(&wanted), wanted);
        std::fs::write(&wanted, "").unwrap();
        std::fs::write(dir.path().join("Orders 2.csv"), "").unwrap();
        assert_eq!(free_name(&wanted), dir.path().join("Orders 3.csv"));
    }

    #[test]
    fn half_a_file_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Orders.csv");
        let mut f = Unfinished::new(&target).unwrap();
        f.write("half").unwrap();
        drop(f);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        let mut f = Unfinished::new(&target).unwrap();
        f.write("whole").unwrap();
        f.finish(&target).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "whole");
    }
}
