//! Folders and files of this Mac that the user chooses.

use crate::state::AppState;
use gpui_kit::{App, AppContext as _, PathPromptOptions, Task};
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
