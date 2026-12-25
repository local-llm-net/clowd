//! Clowd - Local LLM Desktop Application
//!
//! A desktop application for running local LLMs with RAG capabilities,
//! built with Tauri, Vue.js, and TailwindCSS.

// The binary compiles its own copy of the library modules below (rather than
// using `clowd_ui::...`), so items that only the library API or the
// frontend event/serde contract uses look unused here. TODO: switch main.rs
// to the library crate and drop this allow.
#![allow(dead_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Note: mullama declares its own #[global_allocator]; we defer to that so
// the whole binary uses a single allocator. Don't reintroduce a local
// mimalloc declaration unless mullama's is removed.

mod api;
mod commands;
mod error;
mod events;
mod models;
mod remote;
mod state;
mod utils;
#[cfg(windows)]
mod windows_tray;

use std::sync::Arc;
#[cfg(not(windows))]
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
#[cfg(not(windows))]
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager};
use tokio::sync::RwLock;
use tracing::info;

use clowd_inference::{EmbeddingEngine, InferenceEngine, ModelCatalog};
use clowd_scripting::ScriptingEngine;
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage, Storage, VectorStorage};

use commands::settings::SettingsData;
use state::AppState;

/// Clowd's data directory: $CLOWD_HOME, else ~/.clowd.
fn clowd_home() -> std::path::PathBuf {
    clowd_core::clowd_home()
}

/// Register the runtime-selected CPU backends (libggml-cpu-<isa>.so) when
/// they are not next to the executable.
///
/// `ggml_backend_load_all()` (called by `mullama::backend_init`) only scans
/// the executable's directory and the working directory. That covers dev
/// builds (target/<profile>/), but the .deb and AppImage install the binary to
/// usr/bin and the libraries to usr/lib/Clowd, so point ggml there first.
/// Without a CPU backend no model can load.
fn load_bundled_cpu_backends() {
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn ggml_backend_load_all_from_path(dir_path: *const std::os::raw::c_char);
        }
        fn has_cpu_variants(dir: &std::path::Path) -> bool {
            std::fs::read_dir(dir)
                .map(|entries| {
                    entries.flatten().any(|e| {
                        let name = e.file_name();
                        let name = name.to_string_lossy();
                        name.starts_with("libggml-cpu-") && name.ends_with(".so")
                    })
                })
                .unwrap_or(false)
        }
        let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.canonicalize().ok())
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        else {
            return;
        };
        if has_cpu_variants(&exe_dir) {
            return;
        }
        let bundled = exe_dir.join("../lib/Clowd");
        if has_cpu_variants(&bundled) {
            if let Ok(dir) = std::ffi::CString::new(bundled.to_string_lossy().as_bytes()) {
                info!("Loading ggml CPU backends from {}", bundled.display());
                unsafe { ggml_backend_load_all_from_path(dir.as_ptr()) };
            }
        }
    }
}

fn main() {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clowd=info,clowd_ui=info".into()),
        )
        .init();

    info!("Starting clowd...");

    // Initialize the llama/ggml backend once, on the main thread, before any
    // model is loaded from a worker thread. This is mullama's intended startup
    // step and avoids initializing native backends off the main thread.
    load_bundled_cpu_backends();
    clowd_inference::mullama::backend_init();

    // Setup data directory
    let data_dir = clowd_home();
    if !data_dir.exists() {
        std::fs::create_dir_all(&data_dir).expect("Failed to create data directory");
    }
    info!("Data directory: {}", data_dir.display());

    // Create models directory
    let models_dir = data_dir.join("models");
    if !models_dir.exists() {
        std::fs::create_dir_all(&models_dir).expect("Failed to create models directory");
    }

    // Initialize storage
    let db_path = data_dir.join("clowd.db");
    let storage = SqliteStorage::new(&db_path).expect("Failed to create storage");
    storage.init().expect("Failed to initialize storage");
    let storage = Arc::new(storage);
    info!("Storage initialized at: {}", db_path.display());

    // Create tokio runtime for initialization
    let runtime = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");

    // Load persisted settings (or defaults if missing/corrupt)
    let settings = SettingsData::load_or_default(&data_dir);
    info!(
        "Settings loaded (theme={}, api_enabled={}, offline={})",
        settings.appearance.theme, settings.api.api_enabled, settings.privacy.offline_mode
    );
    if settings.privacy.offline_mode {
        // model2vec / hf-hub: use the local cache only, never the network.
        std::env::set_var("HF_HUB_OFFLINE", "1");
    }

    // Initialize inference engine
    let engine = runtime.block_on(async { InferenceEngine::new() });
    engine.set_runtime_options(settings.runtime_options());
    let engine = Arc::new(RwLock::new(engine));
    info!(
        "Inference engine initialized ({:?})",
        settings.runtime_options()
    );

    // Initialize scripting engine
    let scripting = Arc::new(ScriptingEngine::new(engine.clone()));
    info!("Scripting engine initialized");

    // Initialize search index (Tantivy)
    let index_dir = data_dir.join("search_index");
    let search_index = SearchIndex::new(&index_dir).expect("Failed to create search index");
    let search_index = Arc::new(search_index);
    info!("Search index initialized at: {}", index_dir.display());

    // Initialize vector storage for embeddings
    let embedding_dims = ModelCatalog::default_embedding_dimensions();
    let vector_db_path = data_dir.join("vectors.db");
    let vector_conn =
        rusqlite::Connection::open(&vector_db_path).expect("Failed to open vector database");
    let vector_storage = SqliteVecStorage::new(vector_conn, embedding_dims);
    vector_storage
        .init()
        .expect("Failed to initialize vector storage");
    let vector_storage = Arc::new(vector_storage);
    info!(
        "Vector storage initialized at: {} ({} dims)",
        vector_db_path.display(),
        embedding_dims
    );

    // Initialize embedding engine (model loaded later via command)
    let embedding_engine = Arc::new(RwLock::new(EmbeddingEngine::new(embedding_dims)));
    info!("Embedding engine initialized (model not yet loaded)");

    // Snapshot tool config before settings move into AppState.
    let tool_config = settings.tools.clone();
    let offline = settings.privacy.offline_mode;

    // Create app state (wrapped in Arc for API server sharing)
    let app_state = Arc::new(AppState::new(
        storage,
        engine,
        embedding_engine,
        search_index,
        vector_storage,
        scripting,
        models_dir,
        data_dir,
        settings,
    ));

    // Populate the tool registry from settings. Built-ins first, then MCP
    // servers are added by config; actual MCP child processes are spawned
    // lazily in a background task below.
    {
        use clowd_tools::{
            Calculator, CodeStructureTool, FetchUrlTool, FileTools, McpServerConfig, WebSearchTool,
        };
        use std::sync::Arc as StdArc;
        let mut tools = runtime.block_on(async { app_state.tools.write().await });
        // Tree-sitter code-structure tool: always available to coding models.
        tools.register_builtin(StdArc::new(CodeStructureTool::new()));
        if tool_config.enable_calculator {
            tools.register_builtin(StdArc::new(Calculator::new()));
        }
        if tool_config.enable_web_search && !offline {
            tools.register_builtin(StdArc::new(
                WebSearchTool::new().with_brave_key(tool_config.brave_api_key.clone()),
            ));
            tools.register_builtin(StdArc::new(FetchUrlTool::new()));
        }
        if tool_config.enable_file_tools {
            let workspace = app_state.data_dir.join("workspace");
            let (reader, writer) = FileTools::pair(workspace);
            tools.register_builtin(StdArc::new(reader));
            tools.register_builtin(StdArc::new(writer));
        }
        for server in &tool_config.mcp_servers {
            if !server.enabled {
                continue;
            }
            tools.add_mcp_server(McpServerConfig {
                name: server.name.clone(),
                command: server.command.clone(),
                args: server.args.clone(),
                env: server.env.clone(),
                timeout_secs: server.timeout_secs,
            });
        }
    }

    // Spawn MCP connect_all in the background so app startup isn't blocked.
    {
        let tools = app_state.tools.clone();
        tauri::async_runtime::spawn(async move {
            let mut guard = tools.write().await;
            if let Err(e) = guard.connect_mcp().await {
                tracing::warn!("MCP connect_all returned: {}", e);
            }
        });
    }

    // Load the default potion embedder in the background. It is a tiny
    // (~30 MB) CPU-only Model2Vec model that downloads quickly on first run;
    // vector search becomes available once it is ready.
    {
        let embedding_engine = app_state.embedding_engine.clone();
        let embedding_loaded = app_state.embedding_loaded.clone();
        tauri::async_runtime::spawn(async move {
            let mut engine = embedding_engine.write().await;
            match engine.init(clowd_inference::DEFAULT_POTION_MODEL).await {
                Ok(()) => {
                    let dims = engine.dimension();
                    drop(engine);
                    *embedding_loaded.write().await = true;
                    tracing::info!("Potion embedder ready ({} dims)", dims);
                }
                Err(e) => tracing::warn!(
                    "Failed to load default embedder {}: {}",
                    clowd_inference::DEFAULT_POTION_MODEL,
                    e
                ),
            }
        });
    }

    info!("Starting Tauri application...");

    // Log model manager budget info
    {
        let manager = runtime.block_on(async { app_state.model_manager.read().await });
        let budget_gb = manager.budget() as f64 / (1024.0 * 1024.0 * 1024.0);
        info!("Model manager RAM budget: {:.2} GB", budget_gb);
    }

    // Log default model config
    {
        let config = runtime.block_on(async { app_state.get_default_config().await });
        info!(
            "Default models: chat={}, embed={}, auto_load={}",
            config.chat_model, config.embed_model, config.auto_load
        );
    }

    // Run Tauri application
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(|app| {
            #[cfg(windows)]
            let _ = api::companion::APP.set(app.handle().clone());
            #[cfg(windows)]
            windows_tray::setup(app)?;
            #[cfg(not(windows))]
            {
                // Build system tray menu
                let show_item = MenuItemBuilder::with_id("show", "Show Clowd").build(app)?;
                let new_chat_item =
                    MenuItemBuilder::with_id("new_chat", "New Conversation").build(app)?;
                let separator = PredefinedMenuItem::separator(app)?;
                let quit_item = MenuItemBuilder::with_id("quit", "Quit Clowd").build(app)?;

                let tray_menu = MenuBuilder::new(app)
                    .items(&[&show_item, &new_chat_item, &separator, &quit_item])
                    .build()?;

                // Create system tray icon
                let _tray = TrayIconBuilder::new()
                    .icon_templated(app.default_window_icon().unwrap().clone())
                    .menu(&tray_menu)
                    .on_menu_event(move |app, event| match event.id().as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "new_chat" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                                let _ = window.emit("tray:new-conversation", ());
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if matches!(event, tauri::tray::TrayIconEvent::Click { .. }) {
                            let app = tray.app_handle();
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    })
                    .build(app)?;
            }

            // Override window close to minimize to tray
            if let Some(window) = app.get_webview_window("main") {
                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_clone.hide();
                    }
                });
            }

            // Start the API server if it was left enabled, and reload the
            // last chat model, in the background.
            let state = app.state::<Arc<AppState>>().inner().clone();
            #[cfg(windows)]
            commands::windows::watch_resources(state.clone());
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let settings = state.settings.read().await.clone();
                // Remote access keeps the API running; a remembered
                // `tailscale serve` opt-in is reconciled even when off.
                if settings.api.api_enabled
                    || settings.remote.enabled
                    || settings.remote.tailscale_https
                {
                    match commands::settings::apply_settings(&state, &settings).await {
                        Ok(()) => info!(
                            "API server listening on {}",
                            settings.api_config().endpoint()
                        ),
                        Err(e) => tracing::warn!("API server did not start: {}", e),
                    }
                }
                let last = settings.models.last_chat_model.clone();
                if settings.models.auto_load_last_model && !last.is_empty() {
                    if std::path::Path::new(&last).exists() {
                        let _ = handle.emit("model:loading", &last);
                        match commands::models::load_model_path(&state, &last, false).await {
                            Ok(name) => {
                                info!("Reloaded last model: {}", name);
                                let _ = handle.emit("model:loaded", &name);
                            }
                            Err(e) => {
                                tracing::warn!("Could not reload last model {}: {}", last, e);
                                #[cfg(windows)]
                                commands::windows::remember_restore_error(e.message.clone());
                                let _ = handle.emit("model:load-failed", e.to_string());
                            }
                        }
                    } else {
                        tracing::warn!("Last model {} no longer exists", last);
                        #[cfg(windows)]
                        commands::windows::remember_restore_error(
                            "File unavailable. Select a model in Models.".into(),
                        );
                        #[cfg(windows)]
                        let _ = handle.emit(
                            "model:load-failed",
                            "Last model unavailable. Select a model in Models.",
                        );
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // System commands
            commands::system::get_system_info,
            commands::system::get_live_stats,
            #[cfg(windows)]
            windows_tray::windows_tray_status,
            #[cfg(windows)]
            commands::windows::windows_desktop,
            #[cfg(windows)]
            commands::windows::windows_startup,
            #[cfg(windows)]
            commands::windows::windows_theme,
            #[cfg(windows)]
            commands::windows::windows_restore_error,
            #[cfg(windows)]
            commands::windows::windows_check_update,
            #[cfg(windows)]
            commands::windows::windows_open_releases,
            // Settings commands
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::reset_settings,
            // Model commands
            commands::models::list_local_models,
            commands::models::load_model,
            commands::models::unload_model,
            commands::models::get_loaded_model,
            commands::models::download_model,
            commands::models::is_model_loaded,
            commands::models::is_embedding_model_loaded,
            // Catalog commands
            commands::models::get_model_catalog,
            commands::models::get_models_by_type_cmd,
            // Model manager commands
            commands::models::get_model_manager_stats,
            commands::models::get_loaded_models,
            // Default config commands
            commands::models::get_default_model_config,
            commands::models::set_default_model_config,
            // Ollama pull command
            commands::models::pull_ollama_model,
            // Document commands
            commands::documents::list_documents,
            commands::documents::get_document_chunks,
            commands::documents::delete_document,
            commands::documents::process_document,
            #[cfg(windows)]
            commands::folders::preview_folder,
            #[cfg(windows)]
            commands::folders::import_folder_file,
            #[cfg(windows)]
            commands::folders::close_folder,
            #[cfg(windows)]
            commands::folders::organize_file,
            #[cfg(windows)]
            commands::windows::desktop::desktop_open,
            #[cfg(windows)]
            commands::windows::desktop::desktop_windows,
            #[cfg(windows)]
            commands::windows::desktop::focus_desktop_window,
            #[cfg(windows)]
            commands::windows::desktop::desktop_suggest,
            #[cfg(windows)]
            commands::windows::desktop::read_public_page,
            #[cfg(windows)]
            commands::windows::speech::read_aloud,
            #[cfg(windows)]
            commands::windows::plugins::search_plugins,
            // Search commands
            commands::search::search_documents,
            commands::search::retrieve_context,
            // Chat commands
            commands::chat::create_session,
            commands::chat::get_sessions,
            commands::chat::get_session_messages,
            commands::chat::delete_session,
            commands::chat::rename_session,
            commands::chat::send_message,
            commands::chat::send_message_with_attachments,
            commands::chat::stop_generation,
            // API Server commands
            commands::api_server::get_api_server_status,
            commands::api_server::start_api_server,
            commands::api_server::stop_api_server,
            commands::api_server::get_api_server_config,
            commands::api_server::update_api_server_config,
            commands::api_server::get_connection_instructions,
            // Remote access (beta)
            commands::remote::get_remote_access_status,
            commands::remote::set_remote_access,
            commands::remote::regenerate_remote_token,
            commands::remote::generate_api_token,
            commands::remote::set_tailscale_https,
            // Tool / MCP commands
            commands::tools::list_tools,
            commands::tools::test_mcp_server,
            commands::tools::reload_tools,
            // Voice / transcription commands
            commands::transcribe::transcribe_audio_blob,
            commands::transcribe::transcribe_audio_file,
            commands::transcribe::has_whisper_model,
            commands::transcribe::download_whisper_model,
        ])
        .build(tauri::generate_context!())
        .expect("Error building Tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Withdraw the mDNS advertisement so phones stop listing us.
                remote::shutdown(app.state::<Arc<AppState>>().inner());
            }
        });
}
