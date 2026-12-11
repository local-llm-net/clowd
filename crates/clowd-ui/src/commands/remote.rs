//! Settings -> Remote access (beta) commands.
//!
//! These apply immediately (no "Save changes"): each one persists the remote
//! settings, restarts the API server as needed and returns the new status.

use std::sync::Arc;

use tauri::State;

use crate::commands::settings::{apply_settings, SettingsData};
use crate::error::{CommandError, CommandResult};
use crate::remote::{self, RemoteAccessStatus};
use crate::state::AppState;

async fn persist_and_apply(
    state: &Arc<AppState>,
    edit: impl FnOnce(&mut SettingsData),
) -> CommandResult<()> {
    let settings = {
        let mut guard = state.settings.write().await;
        edit(&mut guard);
        guard.ensure_remote_token();
        guard.clone()
    };
    settings
        .save(&state.data_dir)
        .map_err(|e| CommandError::internal(format!("Failed to write settings: {}", e)))?;
    apply_settings(state, &settings).await
}

/// Current remote access status (addresses, Tailscale, pairing link + QR).
#[tauri::command]
pub async fn get_remote_access_status(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<RemoteAccessStatus> {
    Ok(remote::status(state.inner()).await)
}

/// Turn remote access on/off and choose its modes.
#[tauri::command]
pub async fn set_remote_access(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
    lan: bool,
    tailscale: bool,
) -> CommandResult<RemoteAccessStatus> {
    let state = state.inner();
    let result = persist_and_apply(state, |s| {
        s.remote.enabled = enabled;
        s.remote.lan = lan;
        s.remote.tailscale = tailscale;
    })
    .await;
    if let Err(e) = result {
        if enabled {
            // Could not listen: don't leave remote access "on" but dead.
            let _ = persist_and_apply(state, |s| s.remote.enabled = false).await;
        }
        return Err(e);
    }
    Ok(remote::status(state).await)
}

/// Replace the bearer token. The server restarts with the new one, so
/// every paired device (and API client) must pair again.
#[tauri::command]
pub async fn regenerate_remote_token(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<RemoteAccessStatus> {
    let state = state.inner();
    persist_and_apply(state, |s| {
        s.api.auth_token = clowd_api::auth::generate_token();
    })
    .await?;
    Ok(remote::status(state).await)
}

/// A fresh random token (32 bytes, base64url) without saving it. Used by
/// Settings -> API's "Regenerate", which saves with the rest of the form.
#[tauri::command]
pub fn generate_api_token() -> String {
    clowd_api::auth::generate_token()
}

/// Add or remove Clowd's `tailscale serve --https=443` mapping.
#[tauri::command]
pub async fn set_tailscale_https(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> CommandResult<RemoteAccessStatus> {
    let state = state.inner();
    let port = state.settings.read().await.api_port();
    if enabled {
        if let Err(e) = clowd_remote::tailscale::start_https(port).await {
            let msg = e.to_string();
            remote::set_serve_error(state, Some(msg.clone()));
            return Err(CommandError::api_server(msg));
        }
        remote::set_serve_error(state, None);
        persist_and_apply(state, |s| s.remote.tailscale_https = true).await?;
    } else {
        use clowd_remote::tailscale::ServeError;
        match clowd_remote::tailscale::stop_https(port).await {
            // A conflicting mapping isn't Clowd's: leave it, just forget the
            // preference.
            Ok(_) | Err(ServeError::Conflict(_)) | Err(ServeError::NoCli) => {
                remote::set_serve_error(state, None);
                persist_and_apply(state, |s| s.remote.tailscale_https = false).await?;
            }
            Err(e) => {
                let msg = e.to_string();
                remote::set_serve_error(state, Some(msg.clone()));
                return Err(CommandError::api_server(msg));
            }
        }
    }
    Ok(remote::status(state).await)
}
