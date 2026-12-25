//! Windows owns a single notification-area icon, created by the Tauri config.
use tauri::menu::{MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub(crate) struct TrayItems {
    status: MenuItem<Wry>,
    new_chat: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    performance: MenuItem<Wry>,
}

fn status_text(model: Option<&str>, generating: bool) -> String {
    let state = if generating { "Generating" } else { "Ready" };
    match model.filter(|name| !name.trim().is_empty()) {
        Some(name) => {
            // Menu labels interpret ampersands as keyboard mnemonics.
            let name: String = name.chars().filter(|c| !c.is_control()).take(54).collect();
            format!("{state} · {}", name.replace('&', "&&"))
        }
        None if generating => state.into(),
        None => "No model loaded".into(),
    }
}

#[tauri::command]
pub fn windows_tray_status(
    items: tauri::State<'_, TrayItems>,
    model: Option<String>,
    generating: bool,
    manual_threads: u32,
) -> Result<(), String> {
    let mode = if manual_threads == 0 {
        crate::commands::windows::current_profile().name.to_string()
    } else {
        format!("Manual, {manual_threads} threads")
    };
    items
        .status
        .set_text(status_text(model.as_deref(), generating))
        .and_then(|_| items.new_chat.set_enabled(!generating))
        .and_then(|_| items.stop.set_enabled(generating))
        .and_then(|_| items.performance.set_text(format!("&Performance: {mode}…")))
        .map_err(|err| err.to_string())
}

fn show(app: &AppHandle, action: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        if let Some(action) = action {
            let _ = window.emit("tray:action", action);
        }
    }
}

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    let tray = app
        .tray_by_id("main")
        .ok_or_else(|| std::io::Error::other("Missing configured Clowd tray icon"))?;
    let items = TrayItems {
        status: MenuItemBuilder::with_id("status", "Starting Clowd…")
            .enabled(false)
            .build(app)?,
        new_chat: MenuItemBuilder::with_id("new_chat", "&New Conversation")
            .enabled(false)
            .build(app)?,
        stop: MenuItemBuilder::with_id("stop", "&Stop Generating")
            .enabled(false)
            .build(app)?,
        performance: MenuItemBuilder::with_id("performance", "&Performance…").build(app)?,
    };
    let menu = MenuBuilder::new(app)
        .text("show", "&Open Clowd")
        .text("hide", "&Hide Clowd")
        .separator()
        .item(&items.status)
        .item(&items.new_chat)
        .item(&items.stop)
        .text("models", "&Models…")
        .text("connections", "&Connect Tools…")
        .separator()
        .item(&items.performance)
        .text("settings", "Se&ttings…")
        .text("updates", "&Updates…")
        .separator()
        .text("quit", "&Quit Clowd")
        .build()?;
    app.manage(items);
    tray.set_tooltip(Some("Clowd"))?;
    tray.set_show_menu_on_left_click(false)?;
    tray.set_menu(Some(menu))?;
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "show" => show(app, None),
        "hide" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        "stop" => {
            let _ = app.emit("tray:action", "stop");
        }
        action @ ("new_chat" | "models" | "connections" | "settings" | "performance"
        | "updates") => {
            show(app, Some(action));
        }
        "quit" => app.exit(0),
        _ => {}
    });
    tray.on_tray_icon_event(|tray, event| {
        if matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            show(tray.app_handle(), None);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::status_text;

    #[test]
    fn labels_are_single_line_and_escape_windows_mnemonics() {
        assert_eq!(status_text(None, false), "No model loaded");
        assert_eq!(status_text(Some("Q&A\t\n"), true), "Generating · Q&&A");
        assert_eq!(status_text(Some("模型"), false), "Ready · 模型");
    }
}
