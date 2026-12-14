//! Tailscale detection and the optional `tailscale serve` HTTPS mapping.
//!
//! Everything goes through the user's `tailscale` CLI; Clowd never talks to
//! tailscaled directly and never touches Funnel. The only serve change Clowd
//! makes is one HTTPS:443 mapping to `http://127.0.0.1:<port>`, added and
//! removed on request, and only when port 443 was free beforehand.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::net;

/// How long a `tailscale` invocation may take. `tailscale serve` can block
/// on an interactive "enable Serve for your tailnet" prompt; we give up and
/// surface the link instead.
const STATUS_TIMEOUT: Duration = Duration::from_secs(4);
const SERVE_TIMEOUT: Duration = Duration::from_secs(20);

/// Where the status came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StatusSource {
    /// `tailscale status --json`.
    Cli,
    /// No usable CLI; a Tailscale address was found on a local interface.
    Interface,
    /// Nothing found.
    None,
}

/// What the UI and the pairing link need to know about Tailscale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleStatus {
    /// The `tailscale` CLI was found.
    pub cli_available: bool,
    pub source: StatusSource,
    /// tailscaled's `BackendState` ("Running", "NeedsLogin", "Stopped"...).
    pub backend_state: Option<String>,
    /// Connected to the tailnet (BackendState "Running", or an interface
    /// address when only the fallback is available).
    pub running: bool,
    pub ipv4: Option<Ipv4Addr>,
    pub ipv6: Option<Ipv6Addr>,
    /// MagicDNS name without the trailing dot (`host.tailnet.ts.net`).
    pub dns_name: Option<String>,
    /// The tailnet can issue HTTPS certificates for this node (non-empty
    /// `CertDomains`). Needed for `tailscale serve --https`.
    pub https_available: bool,
    /// Why the CLI could not be used, if it could not.
    pub error: Option<String>,
}

impl TailscaleStatus {
    fn not_found() -> Self {
        Self {
            cli_available: false,
            source: StatusSource::None,
            backend_state: None,
            running: false,
            ipv4: None,
            ipv6: None,
            dns_name: None,
            https_available: false,
            error: None,
        }
    }

    /// `http://<tailscale-ipv4>:<port>`, when connected.
    pub fn ip_url(&self, port: u16) -> Option<String> {
        self.running
            .then_some(self.ipv4)
            .flatten()
            .map(|ip| format!("http://{}:{}", ip, port))
    }

    /// `https://<magicdns-name>`, the URL `tailscale serve --https=443` uses.
    pub fn https_url(&self) -> Option<String> {
        self.dns_name.as_ref().map(|d| format!("https://{}", d))
    }
}

/// Parse `tailscale status --json` (only the fields Clowd needs).
pub fn parse_status(json: &str) -> Result<TailscaleStatus, serde_json::Error> {
    let v: Value = serde_json::from_str(json)?;
    let backend_state = v["BackendState"].as_str().map(str::to_string);
    let me = &v["Self"];
    let ips: Vec<IpAddr> = me["TailscaleIPs"]
        .as_array()
        .or_else(|| v["TailscaleIPs"].as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()?.parse().ok()).collect())
        .unwrap_or_default();
    let dns_name = me["DNSName"]
        .as_str()
        .map(|s| s.trim_end_matches('.').to_string())
        .filter(|s| !s.is_empty());
    let https_available = v["CertDomains"]
        .as_array()
        .is_some_and(|a| a.iter().any(|d| d.as_str().is_some_and(|s| !s.is_empty())));
    Ok(TailscaleStatus {
        cli_available: true,
        source: StatusSource::Cli,
        running: backend_state.as_deref() == Some("Running"),
        backend_state,
        ipv4: ips.iter().find_map(|ip| match ip {
            IpAddr::V4(v4) => Some(*v4),
            _ => None,
        }),
        ipv6: ips.iter().find_map(|ip| match ip {
            IpAddr::V6(v6) => Some(*v6),
            _ => None,
        }),
        dns_name,
        https_available,
        error: None,
    })
}

/// Locate the `tailscale` CLI: `$PATH`, then the standard macOS and Windows
/// install locations.
pub fn find_cli() -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        "tailscale.exe"
    } else {
        "tailscale"
    };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let fallbacks: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
            "/usr/local/bin/tailscale",
            "/opt/homebrew/bin/tailscale",
        ]
    } else if cfg!(windows) {
        &[r"C:\Program Files\Tailscale\tailscale.exe"]
    } else {
        &[
            "/usr/bin/tailscale",
            "/usr/local/bin/tailscale",
            "/usr/sbin/tailscale",
        ]
    };
    fallbacks.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Output of one CLI run.
#[derive(Debug)]
struct CliOutput {
    success: bool,
    timed_out: bool,
    stdout: String,
    stderr: String,
}

impl CliOutput {
    fn combined(&self) -> String {
        format!("{}\n{}", self.stdout, self.stderr)
            .trim()
            .to_string()
    }
}

async fn run(cli: &Path, args: &[&str], timeout: Duration) -> std::io::Result<CliOutput> {
    let mut child = tokio::process::Command::new(cli)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let read_out = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_end(&mut buf).await;
        }
        buf
    });
    let read_err = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_end(&mut buf).await;
        }
        buf
    });
    let (success, timed_out) = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(status) => (status?.success(), false),
        Err(_) => {
            let _ = child.kill().await;
            (false, true)
        }
    };
    let grab = |h: tokio::task::JoinHandle<Vec<u8>>| async move {
        match tokio::time::timeout(Duration::from_secs(2), h).await {
            Ok(Ok(b)) => String::from_utf8_lossy(&b).into_owned(),
            _ => String::new(),
        }
    };
    Ok(CliOutput {
        success,
        timed_out,
        stdout: grab(read_out).await,
        stderr: grab(read_err).await,
    })
}

/// Current Tailscale status: the CLI when available, else a Tailscale
/// address on a local interface.
pub async fn status() -> TailscaleStatus {
    let fallback = |cli_available: bool, error: Option<String>| {
        let ips = net::tailscale_interface_ips();
        let mut s = TailscaleStatus::not_found();
        s.cli_available = cli_available;
        s.error = error;
        s.ipv4 = ips.iter().find_map(|ip| match ip {
            IpAddr::V4(v4) => Some(*v4),
            _ => None,
        });
        s.ipv6 = ips.iter().find_map(|ip| match ip {
            IpAddr::V6(v6) => Some(*v6),
            _ => None,
        });
        if !ips.is_empty() {
            s.source = StatusSource::Interface;
            s.running = true;
        }
        s
    };

    let Some(cli) = find_cli() else {
        return fallback(false, None);
    };
    match run(&cli, &["status", "--json"], STATUS_TIMEOUT).await {
        // `status --json` exits non-zero when logged out but still prints JSON.
        Ok(out) if !out.stdout.trim().is_empty() => match parse_status(&out.stdout) {
            Ok(s) => s,
            Err(e) => fallback(
                true,
                Some(format!("unexpected `tailscale status` output: {}", e)),
            ),
        },
        Ok(out) => fallback(
            true,
            Some(if out.timed_out {
                "`tailscale status` timed out (is tailscaled running?)".to_string()
            } else {
                first_line(&out.combined())
            }),
        ),
        Err(e) => fallback(true, Some(format!("could not run tailscale: {}", e))),
    }
}

fn first_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("tailscale failed")
        .to_string()
}

// ----- tailscale serve -----

/// State of HTTPS port 443 in this node's serve config, from Clowd's point
/// of view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ServeState {
    /// Port 443 is not served: Clowd may add its mapping.
    Off,
    /// Port 443 proxies `/` to this Clowd (and nothing else).
    Ours,
    /// Port 443 is used by something else; Clowd leaves it alone.
    Conflict { detail: String },
    /// The CLI is missing or the status could not be read.
    Unavailable { detail: String },
}

/// Whether a serve `Proxy` target points at `127.0.0.1:<port>`.
fn is_our_target(proxy: &str, port: u16) -> bool {
    let t = proxy.trim().trim_end_matches('/');
    let t = t.strip_prefix("http://").unwrap_or(t);
    [format!("127.0.0.1:{}", port), format!("localhost:{}", port)]
        .iter()
        .any(|want| t == want)
}

/// Interpret `tailscale serve status --json` for HTTPS:443 and Clowd's
/// local `port`.
pub fn serve_state(json: &str, port: u16) -> ServeState {
    let v: Value = match serde_json::from_str(json.trim()) {
        Ok(v) => v,
        Err(e) => {
            return ServeState::Unavailable {
                detail: format!("unexpected `tailscale serve status` output: {}", e),
            }
        }
    };
    // Foreground `tailscale serve` sessions live under "Foreground"; any use
    // of 443 there is someone else's.
    if let Some(fg) = v["Foreground"].as_object() {
        if fg.values().any(uses_443) {
            return ServeState::Conflict {
                detail: "a foreground `tailscale serve` session is using HTTPS port 443".into(),
            };
        }
    }
    if !uses_443(&v) {
        return ServeState::Off;
    }

    let web_443: Vec<(&String, &Value)> = v["Web"]
        .as_object()
        .map(|m| m.iter().filter(|(k, _)| k.ends_with(":443")).collect())
        .unwrap_or_default();
    let tcp = &v["TCP"]["443"];
    let funnel = v["AllowFunnel"]
        .as_object()
        .is_some_and(|m| m.iter().any(|(k, on)| k.ends_with(":443") && on == true));
    if funnel {
        return ServeState::Conflict {
            detail: "Funnel is enabled on port 443; Clowd only manages private tailnet HTTPS"
                .into(),
        };
    }
    if tcp["HTTPS"] != true || tcp.get("TCPForward").is_some() || web_443.len() != 1 {
        return ServeState::Conflict {
            detail: "HTTPS port 443 is already used by another `tailscale serve` mapping".into(),
        };
    }
    let handlers = web_443[0].1["Handlers"].as_object();
    match handlers {
        Some(h)
            if h.len() == 1
                && h.get("/")
                    .and_then(|r| r["Proxy"].as_str())
                    .is_some_and(|p| is_our_target(p, port)) =>
        {
            ServeState::Ours
        }
        _ => {
            let what = handlers
                .map(|h| {
                    h.iter()
                        .map(|(path, r)| {
                            let target = r["Proxy"]
                                .as_str()
                                .or_else(|| r["Path"].as_str())
                                .or_else(|| r["Text"].as_str().map(|_| "text"))
                                .unwrap_or("?");
                            format!("{} -> {}", path, target)
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            ServeState::Conflict {
                detail: format!("HTTPS port 443 is already served by tailscale ({})", what),
            }
        }
    }
}

fn uses_443(cfg: &Value) -> bool {
    cfg["TCP"].get("443").is_some()
        || cfg["Web"]
            .as_object()
            .is_some_and(|m| m.keys().any(|k| k.ends_with(":443")))
}

/// Turn tailscale's error output into something a user can act on.
pub fn explain_serve_error(output: &str, timed_out: bool) -> String {
    let lower = output.to_ascii_lowercase();
    let link = output
        .split_whitespace()
        .find(|w| w.starts_with("https://login.tailscale.com/"))
        .map(|w| w.trim_end_matches(['.', ',', ')']).to_string());
    if lower.contains("serve is not enabled")
        || lower.contains("not enabled on your tailnet")
        || lower.contains("/f/serve")
        || lower.contains("https is not enabled")
        || lower.contains("https certificates")
        || lower.contains("enable https")
        || (timed_out && link.is_some())
    {
        let how = link
            .map(|l| format!("Open {} to enable it", l))
            .unwrap_or_else(|| {
                "In the Tailscale admin console (DNS page) enable MagicDNS and HTTPS Certificates"
                    .to_string()
            });
        return format!(
            "HTTPS is not enabled for your tailnet yet. {}, then try again.",
            how
        );
    }
    if lower.contains("access denied")
        || lower.contains("permission denied")
        || lower.contains("operator")
        || lower.contains("must be root")
    {
        return "Tailscale refused the change: this user is not allowed to change tailscale \
                settings. Run `sudo tailscale set --operator=$USER` once, then try again."
            .to_string();
    }
    if timed_out {
        return "`tailscale serve` did not finish in time; run it in a terminal to see what it is waiting for.".to_string();
    }
    if output.trim().is_empty() {
        "tailscale serve failed".to_string()
    } else {
        format!("tailscale serve failed: {}", first_line(output))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("The tailscale command-line tool was not found. Install Tailscale first.")]
    NoCli,
    #[error("Tailscale is not connected (state: {0}). Log in and connect first.")]
    NotRunning(String),
    #[error("HTTPS is not enabled for your tailnet yet. In the Tailscale admin console (DNS page) enable MagicDNS and HTTPS Certificates, then try again.")]
    HttpsDisabled,
    #[error("Not changing tailscale serve: {0}")]
    Conflict(String),
    #[error("{0}")]
    Failed(String),
}

/// Read the serve state for Clowd's `port`.
pub async fn current_serve_state(port: u16) -> ServeState {
    let Some(cli) = find_cli() else {
        return ServeState::Unavailable {
            detail: "tailscale CLI not found".into(),
        };
    };
    match run(&cli, &["serve", "status", "--json"], STATUS_TIMEOUT).await {
        Ok(out) if out.success => serve_state(&out.stdout, port),
        Ok(out) => ServeState::Unavailable {
            detail: first_line(&out.combined()),
        },
        Err(e) => ServeState::Unavailable {
            detail: e.to_string(),
        },
    }
}

/// Add the HTTPS:443 -> `http://127.0.0.1:<port>` mapping, unless 443 is
/// already in use by something else. Never enables Funnel.
pub async fn start_https(port: u16) -> Result<ServeState, ServeError> {
    let cli = find_cli().ok_or(ServeError::NoCli)?;
    let st = status().await;
    if !st.running {
        return Err(ServeError::NotRunning(
            st.backend_state.unwrap_or_else(|| "unknown".into()),
        ));
    }
    if st.source == StatusSource::Cli && !st.https_available {
        return Err(ServeError::HttpsDisabled);
    }
    match current_serve_state(port).await {
        ServeState::Ours => return Ok(ServeState::Ours),
        ServeState::Off => {}
        ServeState::Conflict { detail } => return Err(ServeError::Conflict(detail)),
        ServeState::Unavailable { detail } => return Err(ServeError::Failed(detail)),
    }
    let target = format!("http://127.0.0.1:{}", port);
    let out = run(
        &cli,
        &["serve", "--bg", "--https=443", &target],
        SERVE_TIMEOUT,
    )
    .await
    .map_err(|e| ServeError::Failed(e.to_string()))?;
    if !out.success {
        return Err(ServeError::Failed(explain_serve_error(
            &out.combined(),
            out.timed_out,
        )));
    }
    match current_serve_state(port).await {
        ServeState::Ours => Ok(ServeState::Ours),
        other => Err(ServeError::Failed(format!(
            "tailscale serve reported success but the mapping is not in place ({:?})",
            other
        ))),
    }
}

/// Remove Clowd's HTTPS:443 mapping (and only that one): runs
/// `tailscale serve --https=443 off`, never `tailscale serve reset`.
pub async fn stop_https(port: u16) -> Result<ServeState, ServeError> {
    let cli = find_cli().ok_or(ServeError::NoCli)?;
    match current_serve_state(port).await {
        ServeState::Ours => {}
        ServeState::Off => return Ok(ServeState::Off),
        ServeState::Conflict { detail } => return Err(ServeError::Conflict(detail)),
        ServeState::Unavailable { detail } => return Err(ServeError::Failed(detail)),
    }
    let out = run(&cli, &["serve", "--https=443", "off"], SERVE_TIMEOUT)
        .await
        .map_err(|e| ServeError::Failed(e.to_string()))?;
    if !out.success {
        return Err(ServeError::Failed(explain_serve_error(
            &out.combined(),
            out.timed_out,
        )));
    }
    Ok(current_serve_state(port).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = include_str!("fixtures/tailscale-status.json");
    const STATUS_LOGGED_OUT: &str = include_str!("fixtures/tailscale-status-needs-login.json");

    #[test]
    fn parses_running_status() {
        let s = parse_status(STATUS).unwrap();
        assert_eq!(s.source, StatusSource::Cli);
        assert!(s.running);
        assert_eq!(s.backend_state.as_deref(), Some("Running"));
        assert_eq!(s.ipv4, Some("100.101.102.103".parse().unwrap()));
        assert_eq!(s.ipv6, Some("fd7a:115c:a1e0::1234:5678".parse().unwrap()));
        assert_eq!(s.dns_name.as_deref(), Some("laptop.example-tailnet.ts.net"));
        assert!(s.https_available);
        assert_eq!(
            s.ip_url(11435).as_deref(),
            Some("http://100.101.102.103:11435")
        );
        assert_eq!(
            s.https_url().as_deref(),
            Some("https://laptop.example-tailnet.ts.net")
        );
    }

    #[test]
    fn parses_logged_out_status() {
        let s = parse_status(STATUS_LOGGED_OUT).unwrap();
        assert!(!s.running);
        assert_eq!(s.backend_state.as_deref(), Some("NeedsLogin"));
        assert_eq!(s.ipv4, None);
        assert_eq!(s.dns_name, None);
        assert!(!s.https_available);
        assert_eq!(s.ip_url(11435), None);
    }

    #[test]
    fn serve_state_detection() {
        assert_eq!(serve_state("{}", 11435), ServeState::Off);
        assert!(matches!(serve_state("", 1), ServeState::Unavailable { .. }));

        let ours = r#"{"TCP":{"443":{"HTTPS":true}},"Web":{"laptop.example-tailnet.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:11435"}}}}}"#;
        assert_eq!(serve_state(ours, 11435), ServeState::Ours);
        // Same mapping, different Clowd port: not ours.
        assert!(matches!(
            serve_state(ours, 11500),
            ServeState::Conflict { .. }
        ));

        let other = r#"{"TCP":{"443":{"HTTPS":true}},"Web":{"laptop.example-tailnet.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}}}"#;
        let ServeState::Conflict { detail } = serve_state(other, 11435) else {
            panic!("expected conflict")
        };
        assert!(detail.contains("127.0.0.1:3000"));

        let extra_path = r#"{"TCP":{"443":{"HTTPS":true}},"Web":{"h:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:11435"},"/grafana":{"Proxy":"http://127.0.0.1:3000"}}}}}"#;
        assert!(matches!(
            serve_state(extra_path, 11435),
            ServeState::Conflict { .. }
        ));

        let funnel = r#"{"TCP":{"443":{"HTTPS":true}},"Web":{"h:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:11435"}}}},"AllowFunnel":{"h:443":true}}"#;
        assert!(matches!(
            serve_state(funnel, 11435),
            ServeState::Conflict { .. }
        ));

        let tcp_forward = r#"{"TCP":{"443":{"TCPForward":"127.0.0.1:8443"}}}"#;
        assert!(matches!(
            serve_state(tcp_forward, 11435),
            ServeState::Conflict { .. }
        ));

        // Other ports are not our business.
        let other_port = r#"{"TCP":{"8443":{"HTTPS":true}},"Web":{"h:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}}}"#;
        assert_eq!(serve_state(other_port, 11435), ServeState::Off);

        let foreground = r#"{"Foreground":{"abc":{"TCP":{"443":{"HTTPS":true}}}}}"#;
        assert!(matches!(
            serve_state(foreground, 11435),
            ServeState::Conflict { .. }
        ));
    }

    #[test]
    fn serve_errors_are_explained() {
        let msg = explain_serve_error(
            "Serve is not enabled on your tailnet.\nTo enable, visit:\n\n         https://login.tailscale.com/f/serve?node=abc123\n",
            true,
        );
        assert!(msg.contains("HTTPS is not enabled"), "{msg}");
        assert!(
            msg.contains("https://login.tailscale.com/f/serve?node=abc123"),
            "{msg}"
        );

        let msg = explain_serve_error(
            "Access denied: serve config denied\n\nUse 'sudo tailscale serve ...' or set yourself as an operator",
            false,
        );
        assert!(msg.contains("--operator"), "{msg}");

        assert!(explain_serve_error("", true).contains("did not finish"));
        assert_eq!(
            explain_serve_error("boom\nmore", false),
            "tailscale serve failed: boom"
        );
    }

    #[test]
    fn our_target_matching() {
        assert!(is_our_target("http://127.0.0.1:11435", 11435));
        assert!(is_our_target("http://127.0.0.1:11435/", 11435));
        assert!(is_our_target("127.0.0.1:11435", 11435));
        assert!(is_our_target("http://localhost:11435", 11435));
        assert!(!is_our_target("http://127.0.0.1:114350", 11435));
        assert!(!is_our_target("https://127.0.0.1:11435", 11435));
    }
}
