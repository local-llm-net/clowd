//! API Server Configuration

use serde::{Deserialize, Serialize};

/// Configuration for the API server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerConfig {
    pub enabled: bool,
    /// Port to listen on (default: 11435, next to Ollama's 11434 so both can
    /// run side by side).
    pub port: u16,
    /// Host to bind to (default: 127.0.0.1).
    pub host: String,
    /// Further addresses to listen on, on the same port (e.g. the Tailscale
    /// IP next to 127.0.0.1). Empty by default.
    #[serde(default)]
    pub extra_hosts: Vec<String>,
    /// Bearer-token for authentication. `None` = no auth (open).
    #[serde(default)]
    pub api_key: Option<String>,
    /// CORS origin allowlist. Entries may end in `:*` to allow any port
    /// (`http://localhost:*`). Empty or containing "*" → any origin.
    #[serde(default = "default_cors_origins")]
    pub cors_origins: Vec<String>,
}

/// Default API port. Ollama owns 11434; Clowd sits right next to it.
pub const DEFAULT_PORT: u16 = 11435;

/// Local web apps only: any website you visit must not be able to drive
/// your local model through the browser.
pub fn default_cors_origins() -> Vec<String> {
    vec![
        "http://localhost:*".to_string(),
        "http://127.0.0.1:*".to_string(),
    ]
}

impl Default for ApiServerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            host: "127.0.0.1".to_string(),
            extra_hosts: Vec::new(),
            api_key: None,
            cors_origins: default_cors_origins(),
        }
    }
}

impl ApiServerConfig {
    /// `http://host:port` as seen from this machine. A wildcard bind
    /// (`0.0.0.0` / `::`) is reported as `127.0.0.1`, which it includes.
    pub fn endpoint(&self) -> String {
        let host = strip_brackets(&self.host);
        let host = match host.parse::<std::net::IpAddr>() {
            Ok(ip) if ip.is_unspecified() => "127.0.0.1".to_string(),
            Ok(std::net::IpAddr::V6(v6)) => format!("[{}]", v6),
            _ => host.to_string(),
        };
        format!("http://{}:{}", host, self.port)
    }

    /// Every address the server listens on: `host` followed by
    /// `extra_hosts`, without duplicates or blanks.
    pub fn bind_hosts(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for h in std::iter::once(&self.host).chain(self.extra_hosts.iter()) {
            let h = strip_brackets(h.trim()).to_string();
            if !h.is_empty() && !out.contains(&h) {
                out.push(h);
            }
        }
        out
    }

    /// `http://host:port/v1` — OpenAI / Anthropic share this prefix.
    pub fn openai_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// `http://host:port/v1` — same prefix, different routes.
    pub fn anthropic_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// `http://host:port/api` — Ollama uses `/api/...`.
    pub fn ollama_endpoint(&self) -> String {
        format!("{}/api", self.endpoint())
    }

    /// True when CORS should be permissive (no origin allowlist).
    pub fn cors_is_permissive(&self) -> bool {
        self.cors_origins.is_empty() || self.cors_origins.iter().any(|o| o == "*")
    }

    /// Whether `origin` matches the allowlist. The desktop app's own webview
    /// (`tauri://localhost`, `http://tauri.localhost`) is always allowed.
    pub fn origin_allowed(&self, origin: &str) -> bool {
        if self.cors_is_permissive()
            || origin == "tauri://localhost"
            || origin == "http://tauri.localhost"
            || origin == "https://tauri.localhost"
        {
            return true;
        }
        self.cors_origins
            .iter()
            .any(|pattern| match pattern.strip_suffix(":*") {
                Some(base) => {
                    origin == base
                        || origin
                            .strip_prefix(base)
                            .and_then(|rest| rest.strip_prefix(':'))
                            .map(|port| {
                                !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
                            })
                            .unwrap_or(false)
                }
                None => origin == pattern,
            })
    }

    /// Whether every bind address is loopback-only.
    pub fn is_loopback(&self) -> bool {
        self.bind_hosts().iter().all(|h| host_is_loopback(h))
    }
}

fn strip_brackets(host: &str) -> &str {
    host.trim_start_matches('[').trim_end_matches(']')
}

/// `localhost`, `127.x.y.z` or `::1`.
pub fn host_is_loopback(host: &str) -> bool {
    let host = strip_brackets(host);
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_local_and_private() {
        let c = ApiServerConfig::default();
        assert_eq!(c.port, 11435);
        assert_eq!(c.host, "127.0.0.1");
        assert!(c.is_loopback());
        assert!(!c.cors_is_permissive());
    }

    #[test]
    fn port_wildcards() {
        let c = ApiServerConfig::default();
        assert!(c.origin_allowed("http://localhost:5173"));
        assert!(c.origin_allowed("http://127.0.0.1:8080"));
        assert!(c.origin_allowed("http://localhost"));
        assert!(c.origin_allowed("tauri://localhost"));
        assert!(!c.origin_allowed("http://localhost.evil.com:80"));
        assert!(!c.origin_allowed("http://localhost:80x"));
        assert!(!c.origin_allowed("https://example.com"));
    }

    #[test]
    fn exposed_hosts_are_detected() {
        let mut c = ApiServerConfig {
            host: "0.0.0.0".into(),
            ..Default::default()
        };
        assert!(!c.is_loopback());
        c.host = "::1".into();
        assert!(c.is_loopback());
        c.host = "127.0.0.1".into();
        c.extra_hosts = vec!["100.101.102.103".into()];
        assert!(!c.is_loopback());
    }

    #[test]
    fn bind_hosts_and_endpoint() {
        let c = ApiServerConfig {
            host: "0.0.0.0".into(),
            extra_hosts: vec!["0.0.0.0".into(), " ".into(), "[::1]".into()],
            ..Default::default()
        };
        assert_eq!(c.bind_hosts(), vec!["0.0.0.0", "::1"]);
        assert_eq!(c.endpoint(), "http://127.0.0.1:11435");
        let c = ApiServerConfig {
            host: "::1".into(),
            ..Default::default()
        };
        assert_eq!(c.endpoint(), "http://[::1]:11435");
    }
}
