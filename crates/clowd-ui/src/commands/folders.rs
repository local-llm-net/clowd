//! Windows folder imports use a native picker and a short-lived list of reviewed files.
mod scan;

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;
use clowd_core::DocFilter;
use clowd_storage::Storage;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{State, Window};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

struct Selection {
    id: String,
    root: PathBuf,
    directories: Vec<PathBuf>,
    files: Vec<Option<scan::Candidate>>,
}

static SELECTION: Mutex<Option<Selection>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Preview {
    id: String,
    folder: String,
    directories: Vec<String>,
    files: Vec<FileRow>,
    existing: usize,
    skipped: usize,
    limited: bool,
}

#[derive(Serialize)]
struct FileRow {
    name: String,
    bytes: u64,
}

#[tauri::command]
pub async fn preview_folder(
    window: Window,
    state: State<'_, Arc<AppState>>,
    recursive: bool,
) -> CommandResult<Option<Preview>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = window
            .dialog()
            .file()
            .set_title("Choose a folder to review")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let root = folder
            .into_path()
            .map_err(|_| CommandError::invalid_input("Choose a local folder."))?;
        let known = state
            .storage
            .list_documents(&DocFilter::default())?
            .into_iter()
            .filter_map(|doc| doc.source)
            .map(|s| scan::key(s.as_ref()))
            .collect();
        let scan = scan::scan(&root, recursive, &known).map_err(CommandError::invalid_input)?;
        let preview = Preview {
            id: Uuid::new_v4().to_string(),
            folder: root.to_string_lossy().into_owned(),
            directories: scan
                .directories
                .iter()
                .map(|p| {
                    p.strip_prefix(&root)
                        .unwrap_or(p)
                        .to_string_lossy()
                        .into_owned()
                })
                .collect(),
            files: scan
                .files
                .iter()
                .map(|file| FileRow {
                    name: file
                        .path
                        .strip_prefix(&root)
                        .expect("scanned child")
                        .to_string_lossy()
                        .into_owned(),
                    bytes: file.bytes,
                })
                .collect(),
            existing: scan.existing,
            skipped: scan.skipped,
            limited: scan.limited,
        };
        *SELECTION.lock().unwrap_or_else(|e| e.into_inner()) = Some(Selection {
            id: preview.id.clone(),
            root,
            directories: scan.directories,
            files: scan.files.into_iter().map(Some).collect(),
        });
        Ok(Some(preview))
    })
    .await
    .map_err(|_| CommandError::internal("Could not review this folder."))?
}

#[tauri::command]
pub async fn organize_file(
    window: Window,
    id: String,
    index: usize,
    directory: usize,
    stem: String,
) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use tauri_plugin_dialog::MessageDialogButtons;
    if window.label() != "main" {
        return Err("Open Documents in Clowd.".into());
    }
    let (root, file, dir) = {
        let guard = SELECTION.lock().unwrap_or_else(|e| e.into_inner());
        let selection = guard
            .as_ref()
            .filter(|s| s.id == id)
            .ok_or("Review this folder again.")?;
        let file = selection
            .files
            .get(index)
            .and_then(Option::as_ref)
            .ok_or("Select a file.")?;
        let dir = selection
            .directories
            .get(directory)
            .ok_or("Select a valid destination.")?;
        (selection.root.clone(), file.clone(), dir.clone())
    };
    tauri::async_runtime::spawn_blocking(move || {
        let target = file.destination(&root, &dir, &stem)?;
        if !window
            .dialog()
            .message(format!(
                "Change the original file on disk?\n\nFrom: {}\n\nTo: {}",
                file.path.display(),
                target.display()
            ))
            .title("Confirm file change")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
        {
            return Ok(false);
        }
        let mut guard = SELECTION.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard
            .as_mut()
            .filter(|s| s.id == id)
            .and_then(|s| s.files.get_mut(index))
            .ok_or("Review this folder again.")?;
        let current = slot.as_mut().ok_or("Review this folder again.")?;
        if current.path != file.path || current.destination(&root, &dir, &stem)? != target {
            return Err("File changed.".to_string());
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(old: *const u16, new: *const u16) -> i32;
        }
        let wide = |p: &PathBuf| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        // SAFETY: both paths are NUL-terminated and live through the call. MoveFileW refuses replacement.
        if unsafe { MoveFileW(wide(&file.path).as_ptr(), wide(&target).as_ptr()) } == 0 {
            return Err(
                "Could not move the file. Check that it is closed and the destination is writable."
                    .into(),
            );
        }
        current.path = target;
        Ok(true)
    })
    .await
    .map_err(|_| "Could not move the file.")?
}

#[tauri::command]
pub fn close_folder(id: String) {
    let mut selection = SELECTION.lock().unwrap_or_else(|e| e.into_inner());
    if selection.as_ref().is_some_and(|s| s.id == id) {
        *selection = None;
    }
}

#[tauri::command]
pub async fn import_folder_file(
    window: Window,
    state: State<'_, Arc<AppState>>,
    id: String,
    index: usize,
) -> CommandResult<String> {
    let (root, file) = {
        let mut guard = SELECTION.lock().unwrap_or_else(|e| e.into_inner());
        let selection = guard
            .as_mut()
            .filter(|s| s.id == id)
            .ok_or_else(|| CommandError::invalid_input("Choose the folder again."))?;
        let file = selection
            .files
            .get_mut(index)
            .and_then(Option::take)
            .ok_or_else(|| CommandError::invalid_input("File no longer in this selection."))?;
        (selection.root.clone(), file)
    };
    let options = super::documents::options(&state).await;
    let prepared = tauri::async_runtime::spawn_blocking(move || {
        if !file.unchanged(&root) {
            return Err(CommandError::invalid_input(
                "File changed or moved. Review it again.",
            ));
        }
        let prepared = clowd_core::prepare_file(&file.path, options)
            .map_err(|_| CommandError::storage("Could not read this file."))?;
        if prepared.chunks.is_empty() {
            return Err(CommandError::invalid_input("No searchable text found."));
        }
        Ok(prepared)
    })
    .await
    .map_err(|_| CommandError::internal("Could not process this file."))??;
    super::documents::store_prepared(window, state, prepared).await
}
