//! Discovery only. Never take commands, arguments or environment from a listing.
use crate::state::AppState;
use serde_json::Value;
use std::{io::Read, sync::Arc};
use tauri::{State, Window};

#[derive(serde::Serialize)]
pub struct Listing {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) description: String,
    packages: Vec<String>,
}

fn listings(data: &Value) -> Vec<Listing> {
    data["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let official = &entry["_meta"]["io.modelcontextprotocol.registry/official"];
            if official["status"] != "active" || official["isLatest"] != true {
                return None;
            }
            let server = &entry["server"];
            let packages: Vec<_> = server["packages"]
                .as_array()?
                .iter()
                .filter(|p| p["transport"]["type"] == "stdio")
                .filter_map(|p| {
                    Some(
                        format!(
                            "{}: {}",
                            p["registryType"].as_str()?,
                            p["identifier"].as_str()?
                        )
                        .chars()
                        .take(160)
                        .collect::<String>(),
                    )
                })
                .take(4)
                .collect();
            if packages.is_empty() {
                return None;
            }
            Some(Listing {
                name: server["name"].as_str()?.chars().take(160).collect(),
                version: server["version"].as_str()?.chars().take(50).collect(),
                description: server["description"].as_str()?.chars().take(400).collect(),
                packages,
            })
        })
        .take(20)
        .collect()
}

#[tauri::command]
pub async fn search_plugins(
    window: Window,
    state: State<'_, Arc<AppState>>,
    query: String,
) -> Result<Vec<Listing>, String> {
    if window.label() != "main" || state.settings.read().await.privacy.offline_mode {
        return Err("Online plugin search is unavailable in offline mode.".into());
    }
    if !(2..=80).contains(&query.trim().chars().count()) {
        return Err("Enter 2–80 characters.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let response = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .get("https://registry.modelcontextprotocol.io/v0.1/servers")
            .query("search", query.trim())
            .query("version", "latest")
            .query("limit", "50")
            .call()
            .map_err(|_| "Could not reach the MCP Registry.")?;
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(2_000_001)
            .read_to_end(&mut bytes)
            .map_err(|_| "Registry download interrupted.")?;
        if bytes.len() > 2_000_000 {
            return Err("Too many results. Narrow the search.".into());
        }
        let data: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid registry response.")?;
        Ok(listings(&data))
    })
    .await
    .map_err(|_| "Search stopped.")?
}

#[cfg(test)]
mod tests {
    #[test]
    fn filters_remote_and_archived_entries() {
        let mut entry = serde_json::json!({
            "_meta":{"io.modelcontextprotocol.registry/official":{"status":"active","isLatest":true}},
            "server":{"name":"example/time","version":"1","description":"Time","packages":[
                {"identifier":"clock","registryType":"pypi","transport":{"type":"stdio"}},
                {"identifier":"remote","registryType":"npm","transport":{"type":"streamable-http"}}
            ]}
        });
        let mut data = serde_json::json!({"servers":[entry]});
        entry["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = "archived".into();
        data["servers"].as_array_mut().unwrap().push(entry);
        let items = super::listings(&data);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].packages, ["pypi: clock"]);
    }
}
