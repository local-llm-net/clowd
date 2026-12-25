//! Paired requests reuse the main window's commands after local confirmation.
use crate::commands::{
    models, search, tools,
    windows::{desktop, plugins},
};
use crate::state::AppState;
use std::sync::{Arc, OnceLock};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

pub static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn description(action: &str) -> Option<&'static str> {
    Some(match action {
        "documents" => "Share up to five matching document excerpts",
        "plugins" => "Search the public MCP Registry and share results",
        "tools" => "Share the names and descriptions of registered tools",
        "tool" => "Run this connected tool once and share its output. Check the name and arguments carefully: plugins can modify files or send data",
        "summary" => "Read a public page and share a local summary",
        "focus" => "Switch to the window with this exact title",
        "page" => "Fetch a public page and share its text and links",
        "switch" => "Switch the active model for all clients",
        "vision" => "Answer an image question using a projector you select next",
        "search" => "Open a web search in your browser",
        "browser" => "Open a website in your browser",
        "reader" => "Open a website in Clowd Browser",
        "notepad" | "paint" | "explorer" | "calculator" | "settings" | "display" | "sound"
        | "folder" => "Open on this PC",
        _ => return None,
    })
}

pub async fn run(
    state: &Arc<AppState>,
    action: String,
    value: String,
    image: Option<Vec<u8>>,
) -> Result<String, String> {
    let _guard = BUSY
        .try_lock()
        .map_err(|_| "Another companion request is pending.")?;
    let app = APP.get().ok_or("Desktop unavailable.")?;
    let window = app
        .get_webview_window("main")
        .ok_or("Open Clowd first.")?
        .as_ref()
        .window();
    let token = {
        let settings = state.settings.read().await;
        if !settings.remote.enabled || settings.api.auth_token.trim().is_empty() {
            return Err("Enable Remote access first.".into());
        }
        settings.api.auth_token.clone()
    };
    let label = description(&action).ok_or("Unsupported companion action.")?;
    let local = app.state::<Arc<AppState>>();
    if action == "switch"
        && (value == "clowd" || state.loaded_model_name.read().await.as_ref() == Some(&value))
    {
        return Ok("Using the current model.".into());
    }
    let tool = (action == "tool").then(|| parse_tool(&value)).transpose()?;
    let detail = match tool.as_ref() {
        Some(call) => format!("Tool: {:?}\nArguments: {}", call.name, call.arguments),
        None => format!("{value:?}"),
    };
    let prompt = format!("{label} ({action})?\n\nRequest from a paired API client:\n{detail}");
    let started = std::time::Instant::now();
    let approved = tokio::task::spawn_blocking(move || {
        app.dialog()
            .message(prompt)
            .title("Clowd — allow once?")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    })
    .await
    .map_err(|_| "Confirmation unavailable.")?;
    let still_paired = || async {
        let current = state.settings.read().await;
        current.remote.enabled && current.api.auth_token == token
    };
    if !approved || started.elapsed().as_secs() >= 120 || !still_paired().await {
        return Err("Request declined or remote access changed.".into());
    }
    match action.as_str() {
        "switch" => {
            let installed = models::list_local_models(local)
                .await
                .map_err(|_| "Cannot list models.")?;
            let mut matches = installed.iter().filter(|m| m.name == value);
            let model = matches.next().ok_or("Choose an installed model.")?;
            if matches.next().is_some() {
                return Err("Multiple models have this name. Switch on the PC.".into());
            }
            let name = models::load_model_path(state, &model.id, false)
                .await
                .map_err(|_| "Could not load this model.")?;
            let _ = window.emit("model:loaded", &name);
            Ok(name)
        }
        "focus" => {
            let windows = desktop::desktop_windows(window.clone()).await?;
            let mut matches = windows.into_iter().filter(|(_, title)| title == &value);
            let (id, title) = matches.next().ok_or("No window has this title.")?;
            if matches.next().is_some() {
                return Err("Multiple windows match. Switch on the PC.".into());
            }
            desktop::focus_desktop_window(window, id, title).await?;
            Ok("Window activated.".into())
        }
        "documents" => Ok(search::search_documents(local, value, 5)
            .await
            .map_err(|_| "Document search failed.")?
            .into_iter()
            .map(|m| format!("{}\n{}", m.document_title, m.chunk_text))
            .collect::<Vec<_>>()
            .join("\n\n")),
        "plugins" => Ok(plugins::search_plugins(window, local, value)
            .await?
            .into_iter()
            .map(|m| format!("{} {}\n{}", m.name, m.version, m.description))
            .collect::<Vec<_>>()
            .join("\n\n")),
        "tools" => Ok(tools::list_tools(local)
            .await
            .map_err(|_| "Cannot list tools.")?
            .into_iter()
            .map(|m| format!("{}: {}\n{}", m.name, m.description, m.parameters))
            .collect::<Vec<_>>()
            .join("\n")),
        "tool" => {
            let call = tool.ok_or("Missing tool request.")?;
            let settings = state.settings.read().await;
            if call.name != "calculator" && settings.privacy.offline_mode {
                return Err("Only the calculator is available in offline mode.".into());
            }
            if (call.name == "calculator" && !settings.tools.enable_calculator)
                || (call.name == "web_search" && !settings.tools.enable_web_search)
            {
                return Err("Tool disabled.".into());
            }
            drop(settings);
            let registry = state.tools.read().await;
            if !registry.list_tools().iter().any(|t| t.name == call.name) {
                return Err("Tool unavailable. Check connected tools.".into());
            }
            let result = registry
                .call(&call.name, call.arguments)
                .await
                .map_err(|_| "Tool unavailable.")?;
            if !result.success {
                return Err("Tool call failed.".into());
            }
            Ok(result.content.chars().take(24000).collect())
        }
        "page" | "summary" => {
            let page = desktop::read_public_page(local.clone(), value).await?;
            if action == "summary" {
                return desktop::desktop_suggest(local, action, page.text).await;
            }
            let links = page
                .links
                .into_iter()
                .take(10)
                .map(|(label, url)| format!("{label}: {url}"))
                .collect::<Vec<_>>()
                .join("\n");
            Ok(format!("{}\n{}\n{links}", page.url, page.text))
        }
        "vision" => {
            let model_path = state
                .engine
                .read()
                .await
                .loaded_model_path()
                .await
                .ok_or("Load a vision model first.")?;
            let projector = tokio::task::spawn_blocking(move || {
                app.dialog()
                    .file()
                    .set_title("Select the matching mmproj for the active model")
                    .add_filter("Projector", &["gguf"])
                    .blocking_pick_file()
            })
            .await
            .map_err(|_| "File picker unavailable.")?
            .and_then(|p| p.into_path().ok())
            .ok_or("No projector selected.")?;
            if !still_paired().await {
                return Err("Remote access changed.".into());
            }
            let options = state.settings.read().await.sampling_options();
            let input = clowd_inference::model::vision::VisionInput {
                image: String::new(),
                model_path,
                projector: projector.to_string_lossy().into_owned(),
            };
            let rx = state
                .engine
                .read()
                .await
                .vision_with_bytes(
                    vec![clowd_inference::ChatTurn::new("user", value)],
                    options,
                    input,
                    image,
                )
                .await
                .map_err(|_| "Vision model unavailable.")?;
            let mut answer = String::new();
            let mut rx = rx;
            while let Some(t) = rx.recv().await {
                if t.is_done {
                    return t
                        .stats
                        .map(|_| answer)
                        .ok_or_else(|| "Check image, model and projector compatibility.".into());
                }
                answer.push_str(&t.text);
            }
            Err("Image generation interrupted.".into())
        }
        _ => {
            desktop::desktop_open(window, local, action, value).await?;
            Ok("Request completed on the PC.".into())
        }
    }
}

fn parse_tool(value: &str) -> Result<clowd_tools::ToolCall, String> {
    let call: clowd_tools::ToolCall =
        serde_json::from_str(value).map_err(|_| "Provide a tool name and JSON arguments.")?;
    if !call.arguments.is_object()
        || matches!(
            call.name.as_str(),
            "file_read" | "file_write" | "fetch_url" | ""
        )
    {
        return Err("Use document search or the public page reader instead.".into());
    }
    Ok(call)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_reviewed_actions_are_available() {
        assert!(super::parse_tool(r#"{"name":"file_write","arguments":{}}"#).is_err());
        assert!(
            super::parse_tool(r#"{"name":"calculator","arguments":{"expression":"1+2"}}"#).is_ok()
        );
        for action in ["shell", "move", "delete", "install", "write_file", ""] {
            assert!(super::description(action).is_none());
        }
        assert!(super::description("documents").is_some());
    }
}
