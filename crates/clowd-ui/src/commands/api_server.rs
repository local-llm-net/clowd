//! API Server Tauri Commands
//!
//! Commands for managing the integrated API server.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::api::{ApiServer, ApiServerConfig, AppStateProvider};
use crate::error::CommandResult;
use crate::state::AppState;

/// API server status response
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerStatus {
    /// Whether the server is running
    pub running: bool,
    /// Base endpoint URL
    pub endpoint: Option<String>,
    /// Server port
    pub port: u16,
    /// Server host
    pub host: String,
    /// OpenAI-compatible endpoint URL
    pub openai_endpoint: Option<String>,
    /// Anthropic-compatible endpoint URL
    pub anthropic_endpoint: Option<String>,
}

/// Connection instructions for external tools
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInstructions {
    pub cursor: CursorInstructions,
    pub continue_dev: ContinueInstructions,
    pub vscode: VSCodeInstructions,
    pub curl_example: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorInstructions {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinueInstructions {
    pub config_snippet: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VSCodeInstructions {
    pub settings: String,
}

/// Get API server status
#[tauri::command]
pub async fn get_api_server_status(state: State<'_, Arc<AppState>>) -> CommandResult<ApiServerStatus> {
    let server: tokio::sync::RwLockReadGuard<'_, ApiServer> = state.api_server.read().await;
    let config = server.config();

    Ok(ApiServerStatus {
        running: server.is_running(),
        endpoint: server.endpoint(),
        port: config.port,
        host: config.host.clone(),
        openai_endpoint: server.openai_endpoint(),
        anthropic_endpoint: server.anthropic_endpoint(),
    })
}

/// Start the API server
#[tauri::command]
pub async fn start_api_server(state: State<'_, Arc<AppState>>) -> CommandResult<ApiServerStatus> {
    let provider: Arc<dyn clowd_api::InferenceProvider> =
        Arc::new(AppStateProvider::new(Arc::clone(state.inner())));

    {
        let mut server: tokio::sync::RwLockWriteGuard<'_, ApiServer> = state.api_server.write().await;
        server
            .start(provider)
            .await
            .map_err(|e| crate::error::CommandError::internal(e.to_string()))?;
    }

    get_api_server_status(state).await
}

/// Stop the API server
#[tauri::command]
pub async fn stop_api_server(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    let mut server: tokio::sync::RwLockWriteGuard<'_, ApiServer> = state.api_server.write().await;
    server
        .stop()
        .await
        .map_err(|e| crate::error::CommandError::internal(e.to_string()))?;
    Ok(())
}

/// Get API server configuration
#[tauri::command]
pub async fn get_api_server_config(state: State<'_, Arc<AppState>>) -> CommandResult<ApiServerConfig> {
    let server: tokio::sync::RwLockReadGuard<'_, ApiServer> = state.api_server.read().await;
    Ok(server.config().clone())
}

/// Update API server configuration
#[tauri::command]
pub async fn update_api_server_config(
    state: State<'_, Arc<AppState>>,
    config: ApiServerConfig,
) -> CommandResult<()> {
    let mut server: tokio::sync::RwLockWriteGuard<'_, ApiServer> = state.api_server.write().await;

    // If server is running, we need to restart it with new config
    let was_running = server.is_running();
    if was_running {
        server
            .stop()
            .await
            .map_err(|e| crate::error::CommandError::internal(e.to_string()))?;
    }

    server.set_config(config);

    if was_running {
        let provider: Arc<dyn clowd_api::InferenceProvider> =
            Arc::new(AppStateProvider::new(Arc::clone(state.inner())));
        server
            .start(provider)
            .await
            .map_err(|e| crate::error::CommandError::internal(e.to_string()))?;
    }

    Ok(())
}

/// Get connection instructions for external tools
#[tauri::command]
pub async fn get_connection_instructions(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<ConnectionInstructions> {
    let server: tokio::sync::RwLockReadGuard<'_, ApiServer> = state.api_server.read().await;
    let config = server.config();

    let base_url = server
        .endpoint()
        .unwrap_or_else(|| format!("http://{}:{}", config.host, config.port));

    let api_key = config
        .api_key
        .clone()
        .unwrap_or_else(|| "not-needed".to_string());

    Ok(ConnectionInstructions {
        cursor: CursorInstructions {
            base_url: format!("{}/v1", base_url),
            api_key: api_key.clone(),
            model: "clowd".to_string(),
        },
        continue_dev: ContinueInstructions {
            config_snippet: format!(
                r#"{{
  "models": [{{
    "title": "Clowd Local",
    "provider": "openai",
    "model": "clowd",
    "apiBase": "{}/v1",
    "apiKey": "{}"
  }}]
}}"#,
                base_url, api_key
            ),
        },
        vscode: VSCodeInstructions {
            settings: format!(
                r#"{{
  "openai.apiBase": "{}/v1",
  "openai.apiKey": "{}"
}}"#,
                base_url, api_key
            ),
        },
        curl_example: format!(
            r#"curl {}/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{{
    "model": "clowd",
    "messages": [{{"role": "user", "content": "Hello!"}}]
  }}'"#,
            base_url
        ),
    })
}
