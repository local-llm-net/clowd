//! Windows desktop integrations. No extra services or system-wide settings.
mod native;
pub use native::{adapters, auto_threads, conserve_power, file_error, retry_locked};

// The webview may still be starting when a missing model fails immediately.
static RESTORE_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn remember_restore_error(error: String) {
    *RESTORE_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(error);
}

#[tauri::command]
pub fn windows_restore_error() -> Option<String> {
    RESTORE_ERROR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

pub fn watch_power(state: std::sync::Arc<crate::state::AppState>) {
    tauri::async_runtime::spawn(async move {
        let mut previous = None;
        loop {
            let saving = conserve_power();
            if previous != Some(saving) {
                let engine = state.engine.read().await;
                let settings = state.settings.read().await;
                if settings.inference.n_threads == 0 {
                    let mut options = engine.runtime_options();
                    options.n_threads = auto_threads(clowd_core::physical_cores() as i32, saving);
                    options.n_threads_batch = options.n_threads;
                    engine.set_runtime_options(options);
                }
                previous = Some(saving);
            }
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        }
    });
}

#[tauri::command]
pub fn windows_theme(
    window: tauri::WebviewWindow,
    dark: Option<bool>,
) -> Result<Option<[u8; 3]>, String> {
    window
        .set_theme(dark.map(|d| {
            if d {
                tauri::Theme::Dark
            } else {
                tauri::Theme::Light
            }
        }))
        .map_err(|e| e.to_string())?;
    Ok(native::accent())
}

// Use the user's actual Startup folder, including redirected profiles. The
// shortcut belongs to this executable only; never replace an unrelated link.
const STARTUP: &str = r#"
$ErrorActionPreference = 'Stop'
$path = Join-Path ([Environment]::GetFolderPath('Startup')) 'Clowd.lnk'
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut($path)
$exists = Test-Path -LiteralPath $path
if ($exists -and $link.TargetPath -ne $env:CLOWD_PROGRAM) { throw 'A different Clowd shortcut already exists in shell:startup.' }
"#;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Desktop {
    startup: Option<bool>,
    offload: bool,
}

#[tauri::command]
pub async fn windows_desktop() -> Desktop {
    let startup =
        tauri::async_runtime::spawn_blocking(|| native::powershell(&format!("{STARTUP}\n$exists")))
            .await
            .ok()
            .and_then(Result::ok)
            .map(|s| s == "True");
    Desktop {
        startup,
        offload: mullama::supports_gpu_offload(),
    }
}

#[tauri::command]
pub async fn windows_startup(enabled: bool) -> Result<(), String> {
    let action = if enabled {
        r#"$link.TargetPath = $env:CLOWD_PROGRAM
           $link.Arguments = ''
           $link.WorkingDirectory = Split-Path -Parent $env:CLOWD_PROGRAM
           $link.Save()"#
    } else {
        "if ($exists) { Remove-Item -LiteralPath $path }"
    };
    tauri::async_runtime::spawn_blocking(move || {
        native::powershell(&format!("{STARTUP}\n{action}"))
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|_| ())
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_restore_failure_is_reported_once() {
        remember_restore_error("missing file".into());
        assert_eq!(windows_restore_error().as_deref(), Some("missing file"));
        assert_eq!(windows_restore_error(), None);
    }
}
