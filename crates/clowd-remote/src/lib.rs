//! clowd-remote: the pieces behind Settings -> Remote access (beta).
//!
//! - [`net`]: LAN interface detection (skips loopback, VPN, container and
//!   VM interfaces).
//! - [`tailscale`]: `tailscale status --json` parsing and the opt-in
//!   `tailscale serve` HTTPS mapping (never Funnel, never `serve reset`).
//! - [`pairing`]: the `localllm://pair` link (shared pairing spec v1) and its
//!   QR code.
//! - [`mdns`]: `_localllm._tcp` DNS-SD advertisement.
//!
//! The HTTP server and token checks live in `clowd-api`.

pub mod mdns;
pub mod net;
pub mod pairing;
pub mod tailscale;

/// The name shown on the phone: this machine's host name (without a
/// `.local` / domain suffix).
pub fn display_name() -> String {
    let raw = gethostname::gethostname().to_string_lossy().into_owned();
    let short = raw.split('.').next().unwrap_or("").trim();
    if short.is_empty() {
        "Clowd".to_string()
    } else {
        short.to_string()
    }
}

#[cfg(test)]
mod tests {
    /// Prints what this machine looks like. `cargo test -p clowd-remote --
    /// --ignored --nocapture live` (reads interfaces and runs `tailscale
    /// status`/`serve status`; changes nothing).
    #[tokio::test]
    #[ignore]
    async fn live_detection() {
        println!("display name: {}", super::display_name());
        println!("lan: {:?}", super::net::lan_ipv4_addresses());
        let ts = super::tailscale::status().await;
        println!("tailscale: {:?}", ts);
        println!(
            "serve: {:?}",
            super::tailscale::current_serve_state(11435).await
        );
    }
}
