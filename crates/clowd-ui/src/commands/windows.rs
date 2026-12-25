//! Windows desktop integrations. No extra services or system-wide settings.
pub mod desktop;
mod native;
pub mod plugins;
mod profile;
pub mod speech;
pub use native::{adapters, file_error, retry_locked};
use std::sync::{LazyLock, Mutex};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

static PROFILE: LazyLock<Mutex<profile::Profile>> = LazyLock::new(|| {
    let (total, available) = clowd_core::hardware::windows_memory();
    Mutex::new(profile::select(
        clowd_core::physical_cores() as i32,
        total,
        available,
        native::conserve_power(),
        false,
    ))
});

pub fn current_profile() -> profile::Profile {
    *PROFILE.lock().unwrap_or_else(|e| e.into_inner())
}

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

pub fn watch_resources(state: std::sync::Arc<crate::state::AppState>) {
    tauri::async_runtime::spawn(async move {
        let mut system = System::new();
        let pid = sysinfo::Pid::from_u32(std::process::id());
        let mut pressure = profile::Pressure::default();
        let mut primed = false;
        loop {
            system.refresh_memory();
            system.refresh_cpu_usage();
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                false,
                ProcessRefreshKind::new().with_cpu(),
            );
            let total = system.total_memory();
            let available = system.available_memory();
            let own = system.process(pid).map_or(0., |p| p.cpu_usage())
                / system.cpus().len().max(1) as f32;
            let other = (system.global_cpu_usage() - own).max(0.);
            let busy = primed && pressure.update(other, total, available);
            primed = true;
            let next = profile::select(
                clowd_core::physical_cores() as i32,
                total,
                available,
                native::conserve_power(),
                busy,
            );
            if current_profile() != next {
                *PROFILE.lock().unwrap_or_else(|e| e.into_inner()) = next;
                let engine = state.engine.read().await;
                let settings = state.settings.read().await;
                if settings.inference.n_threads == 0 {
                    let mut options = engine.runtime_options();
                    options.n_threads = next.generation;
                    options.n_threads_batch = next.prompt;
                    engine.set_runtime_options(options);
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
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
    version: &'static str,
    revision: Option<&'static str>,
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
        version: env!("CARGO_PKG_VERSION"),
        revision: option_env!("CLOWD_BUILD_REVISION"),
    }
}

#[derive(serde::Serialize)]
pub struct Release {
    version: String,
    newer: bool,
}

#[tauri::command]
pub async fn windows_check_update(
    state: tauri::State<'_, std::sync::Arc<crate::state::AppState>>,
) -> Result<Release, String> {
    if state.settings.read().await.privacy.offline_mode {
        return Err("Offline mode is enabled in Settings → Privacy.".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        use std::io::Read;
        #[derive(serde::Deserialize)]
        struct GithubRelease {
            tag_name: String,
            draft: bool,
            prerelease: bool,
            assets: Vec<Asset>,
        }
        #[derive(serde::Deserialize)]
        struct Asset {
            name: String,
        }
        let response =
            ureq::get("https://api.github.com/repos/local-llm-net/clowd/releases/latest")
                .set("User-Agent", "Clowd-Windows")
                .timeout(std::time::Duration::from_secs(12))
                .call()
                .map_err(|e| format!("GitHub release check failed: {e}"))?;
        let release: GithubRelease =
            serde_json::from_reader(response.into_reader().take(1024 * 1024))
                .map_err(|_| "Invalid GitHub release response.")?;
        let version = release
            .tag_name
            .strip_prefix('v')
            .ok_or("Unexpected release tag.")?;
        let newer = native::newer_version(env!("CARGO_PKG_VERSION"), version)
            .ok_or("Unexpected release version.")?;
        let has = |name: &str| release.assets.iter().any(|a| a.name == name);
        if release.draft
            || release.prerelease
            || !has("SHA256SUMS.txt")
            || !has(&format!("Clowd_{version}_x64-setup.exe"))
            || !has(&format!("Clowd_{version}_x64_en-US.msi"))
        {
            return Err("The Windows release is incomplete. Try again later.".to_string());
        }
        Ok(Release {
            version: version.into(),
            newer,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn windows_open_releases(
    state: tauri::State<'_, std::sync::Arc<crate::state::AppState>>,
) -> Result<(), String> {
    if state.settings.read().await.privacy.offline_mode {
        return Err("Offline mode is enabled in Settings → Privacy.".into());
    }
    native::open_release_page().map_err(|e| e.to_string())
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
