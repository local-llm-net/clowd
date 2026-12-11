//! Remote access (beta) runtime: mDNS advertisement, the optional
//! `tailscale serve` mapping and the status shown in Settings.
//!
//! Where the API server listens is decided by
//! [`SettingsData::api_config_with`]; this module keeps everything around it
//! in step with the settings (see [`reconcile`]).

use std::sync::{Arc, Mutex};

use serde::Serialize;

use clowd_remote::mdns::Advertiser;
use clowd_remote::net::{self, LanAddress};
use clowd_remote::pairing::{self, Reachability};
use clowd_remote::tailscale::{self, ServeState, TailscaleStatus};

use crate::commands::settings::{RemoteSettings, SettingsData};
use crate::state::AppState;

/// Live remote-access state that isn't persisted.
#[derive(Default)]
pub struct RemoteRuntime {
    advertising: Option<Advertising>,
    mdns_error: Option<String>,
    serve_error: Option<String>,
}

struct Advertising {
    advertiser: Advertiser,
    port: u16,
    name: String,
    interfaces: Vec<String>,
}

pub type SharedRemoteRuntime = Arc<Mutex<RemoteRuntime>>;

/// mDNS state for the UI.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MdnsStatus {
    pub active: bool,
    /// DNS-SD instance (`pop-os._localllm._tcp.local.`).
    pub instance: Option<String>,
    pub error: Option<String>,
}

/// Everything Settings -> Remote access shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteAccessStatus {
    pub settings: RemoteSettings,
    /// The bearer token (shared with Settings -> API).
    pub token: String,
    pub display_name: String,
    pub port: u16,
    pub server_running: bool,
    /// Addresses the API server listens on.
    pub listening_on: Vec<String>,
    pub lan_addresses: Vec<LanAddress>,
    pub tailscale: TailscaleStatus,
    /// `tailscale serve` state for HTTPS:443, when Tailscale is connected.
    pub serve: Option<ServeState>,
    pub serve_error: Option<String>,
    /// `https://host.tailnet.ts.net` while Clowd's serve mapping is active.
    pub https_url: Option<String>,
    /// Base URLs in pairing order.
    pub urls: Vec<String>,
    pub pairing_uri: Option<String>,
    /// QR code of `pairing_uri` as an SVG data URL.
    pub qr_code: Option<String>,
    pub mdns: MdnsStatus,
    pub warnings: Vec<String>,
}

fn lock(rt: &SharedRemoteRuntime) -> std::sync::MutexGuard<'_, RemoteRuntime> {
    rt.lock().unwrap_or_else(|p| p.into_inner())
}

/// Start, restart or stop the mDNS advertisement.
async fn update_mdns(state: &Arc<AppState>, want: bool, port: u16, lan: &[LanAddress]) {
    let name = clowd_remote::display_name();
    let interfaces: Vec<String> = lan.iter().map(|l| l.interface.clone()).collect();
    let old = {
        let mut rt = lock(&state.remote);
        let same = rt
            .advertising
            .as_ref()
            .is_some_and(|a| a.port == port && a.name == name && a.interfaces == interfaces);
        if want && same {
            return;
        }
        rt.advertising.take()
    };
    if let Some(old) = old {
        let _ = tokio::task::spawn_blocking(move || old.advertiser.stop()).await;
    }
    if !want {
        lock(&state.remote).mdns_error = None;
        return;
    }
    let lan = lan.to_vec();
    let name2 = name.clone();
    let started = tokio::task::spawn_blocking(move || Advertiser::start(&name2, port, &lan)).await;
    let mut rt = lock(&state.remote);
    match started {
        Ok(Ok(advertiser)) => {
            rt.advertising = Some(Advertising {
                advertiser,
                port,
                name,
                interfaces,
            });
            rt.mdns_error = None;
        }
        Ok(Err(e)) => {
            tracing::warn!("mDNS advertisement failed: {}", e);
            rt.mdns_error = Some(e);
        }
        Err(e) => rt.mdns_error = Some(e.to_string()),
    }
}

/// Bring mDNS and the `tailscale serve` mapping in line with `settings`
/// after the API server was (re)configured. `old_port` is the port the
/// server used before, so a mapping for it can be moved.
pub async fn reconcile(state: &Arc<AppState>, settings: &SettingsData, old_port: u16) {
    let running = state.api_server.read().await.is_running();
    let port = settings.api_port();
    let r = &settings.remote;

    let want_mdns = r.enabled && r.lan && running;
    let lan = if want_mdns {
        net::lan_ipv4_addresses()
    } else {
        Vec::new()
    };
    update_mdns(state, want_mdns, port, &lan).await;

    // Only touch tailscale when the user opted in to the HTTPS mapping
    // (a failed opt-in attempt's error is dropped on the next change).
    if !r.tailscale_https {
        lock(&state.remote).serve_error = None;
        return;
    }
    if old_port != port {
        let _ = tailscale::stop_https(old_port).await;
    }
    let result = if r.enabled && r.tailscale {
        tailscale::start_https(port).await
    } else {
        // Remote access or Tailscale mode is off: take Clowd's mapping down
        // (the preference is kept for when it is turned back on).
        tailscale::stop_https(port).await
    };
    lock(&state.remote).serve_error = result.err().map(|e| e.to_string());
}

/// Stop advertising (app exit). Blocks for up to about a second.
pub fn shutdown(state: &AppState) {
    let adv = lock(&state.remote).advertising.take();
    if let Some(a) = adv {
        a.advertiser.stop();
    }
}

/// Record (or clear) the last `tailscale serve` error.
pub fn set_serve_error(state: &AppState, error: Option<String>) {
    lock(&state.remote).serve_error = error;
}

/// Gather the current status, re-applying settings first if the network
/// changed under a running server (Tailscale came up after Clowd started,
/// the Wi-Fi interface changed).
pub async fn status(state: &Arc<AppState>) -> RemoteAccessStatus {
    let settings = state.settings.read().await.clone();
    let r = settings.remote.clone();
    let port = settings.api_port();
    let lan = net::lan_ipv4_addresses();
    let ts = tailscale::status().await;

    let (mut running, mut listening_on) = {
        let server = state.api_server.read().await;
        (server.is_running(), server.config().bind_hosts())
    };

    if r.enabled {
        let ts_ip_missing = !r.lan
            && r.tailscale
            && ts
                .ipv4
                .is_some_and(|ip| !listening_on.contains(&ip.to_string()));
        if ts_ip_missing || !running {
            if let Err(e) = crate::commands::settings::apply_settings(state, &settings).await {
                tracing::warn!("Remote access: could not re-apply settings: {}", e);
            }
            let server = state.api_server.read().await;
            running = server.is_running();
            listening_on = server.config().bind_hosts();
        } else if r.lan {
            // Re-advertise if the LAN interfaces changed.
            update_mdns(state, running, port, &lan).await;
        }
    }

    let serve = if ts.cli_available && ts.running {
        Some(tailscale::current_serve_state(port).await)
    } else {
        None
    };
    let https_url = if serve == Some(ServeState::Ours) {
        ts.https_url()
    } else {
        None
    };

    let lan_ips: Vec<std::net::Ipv4Addr> = lan.iter().map(|l| l.ip).collect();
    let reach = Reachability {
        lan: if r.lan { &lan_ips } else { &[] },
        tailscale_https: if r.tailscale {
            https_url.as_deref()
        } else {
            None
        },
        tailscale_ip: if r.tailscale && ts.running {
            ts.ipv4
                .filter(|ip| r.lan || listening_on.iter().any(|h| *h == ip.to_string()))
        } else {
            None
        },
    };
    let urls = if r.enabled && running {
        pairing::base_urls(port, &reach)
    } else {
        Vec::new()
    };

    let display_name = clowd_remote::display_name();
    let token = settings.api.auth_token.trim().to_string();
    let pairing_uri = (r.enabled && running && !urls.is_empty() && !token.is_empty())
        .then(|| pairing::pairing_uri(&display_name, &token, &urls));
    let qr_code = pairing_uri
        .as_deref()
        .and_then(|u| pairing::qr_svg_data_url(u).ok());

    let mut warnings = Vec::new();
    if r.enabled {
        if !running {
            warnings.push(
                "The API server is not running, so remote access is unavailable. Check the port in Settings -> API."
                    .to_string(),
            );
        }
        if !r.lan && !r.tailscale {
            warnings.push("Choose Local network and/or Tailscale.".to_string());
        }
        if r.lan && lan.is_empty() {
            warnings.push(
                "No local network address found. Is Wi-Fi or Ethernet connected?".to_string(),
            );
        }
        if r.tailscale && !ts.running {
            warnings.push(if ts.cli_available {
                "Tailscale is installed but not connected.".to_string()
            } else {
                "Tailscale was not found on this computer.".to_string()
            });
        }
    }

    let (mdns, serve_error) = {
        let rt = lock(&state.remote);
        (
            MdnsStatus {
                active: rt.advertising.is_some(),
                instance: rt
                    .advertising
                    .as_ref()
                    .map(|a| a.advertiser.fullname().to_string()),
                error: rt.mdns_error.clone(),
            },
            rt.serve_error.clone(),
        )
    };

    RemoteAccessStatus {
        settings: r,
        token,
        display_name,
        port,
        server_running: running,
        listening_on,
        lan_addresses: lan,
        tailscale: ts,
        serve,
        serve_error,
        https_url,
        urls,
        pairing_uri,
        qr_code,
        mdns,
        warnings,
    }
}
