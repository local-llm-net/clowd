//! mDNS / DNS-SD advertisement of `_localllm._tcp` on the LAN.
//!
//! Advertised only while remote access is on in Local network mode. The TXT
//! record carries `v`, `kind`, `name` and `tls`, never the token.

use std::time::Duration;

use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

use crate::net::LanAddress;
use crate::pairing::{KIND, PAIRING_VERSION};

/// DNS-SD service type (shared pairing spec v1).
pub const SERVICE_TYPE: &str = "_localllm._tcp.local.";

/// DNS labels are at most 63 bytes.
const MAX_LABEL: usize = 63;

/// TXT records for the service. `tls` is whether the advertised port speaks
/// HTTPS (Clowd's LAN port is plain HTTP).
pub fn txt_records(name: &str, tls: bool) -> Vec<(String, String)> {
    vec![
        ("v".into(), PAIRING_VERSION.to_string()),
        ("kind".into(), KIND.into()),
        // key + '=' + value must fit in 255 bytes.
        ("name".into(), truncate_utf8(name, 200).to_string()),
        ("tls".into(), if tls { "1" } else { "0" }.into()),
    ]
}

fn truncate_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `clowd-<hostname>.local.`: a host label of `[a-z0-9-]` that doesn't
/// collide with the OS's own `<hostname>.local` record.
pub fn mdns_host_name(display_name: &str) -> String {
    let mut label: String = display_name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while label.contains("--") {
        label = label.replace("--", "-");
    }
    let label = label.trim_matches('-');
    let label = if label.is_empty() { "host" } else { label };
    let full = format!("clowd-{}", label);
    format!(
        "{}.local.",
        truncate_utf8(&full, MAX_LABEL).trim_end_matches('-')
    )
}

/// A running advertisement. Dropping it without [`Advertiser::stop`] still
/// shuts the responder down, just without the goodbye packets.
pub struct Advertiser {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Advertiser {
    /// Advertise `name` on `port` on the given LAN interfaces.
    pub fn start(name: &str, port: u16, lan: &[LanAddress]) -> Result<Self, String> {
        if lan.is_empty() {
            return Err("no local network interface to advertise on".into());
        }
        let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
        // IPv4 on the LAN interfaces only: the server listens on 0.0.0.0, so
        // IPv6 and virtual/VPN interfaces would advertise dead addresses.
        let _ = daemon.disable_interface(IfKind::IPv6);
        let _ = daemon.disable_interface(IfKind::LoopbackV4);
        let _ = daemon.disable_interface(IfKind::LoopbackV6);

        let instance = truncate_utf8(name, MAX_LABEL);
        let ips: Vec<std::net::IpAddr> = lan.iter().map(|l| l.ip.into()).collect();
        let mut info = ServiceInfo::new(
            SERVICE_TYPE,
            instance,
            &mdns_host_name(name),
            &ips[..],
            port,
            &txt_records(name, false)[..],
        )
        .map_err(|e| e.to_string())?
        .enable_addr_auto();
        let mut names: Vec<IfKind> = Vec::new();
        for l in lan {
            if !names
                .iter()
                .any(|k| matches!(k, IfKind::Name(n) if *n == l.interface))
            {
                names.push(IfKind::Name(l.interface.clone()));
            }
        }
        info.set_interfaces(names);
        let fullname = info.get_fullname().to_string();
        daemon.register(info).map_err(|e| e.to_string())?;
        tracing::info!(
            "mDNS: advertising {} on port {} ({})",
            fullname,
            port,
            lan.iter()
                .map(|l| format!("{} {}", l.interface, l.ip))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(Self { daemon, fullname })
    }

    /// The full DNS-SD instance name.
    pub fn fullname(&self) -> &str {
        &self.fullname
    }

    /// Withdraw the advertisement (sends goodbye packets) and stop the
    /// responder. Blocks for at most about a second.
    pub fn stop(self) {
        if let Ok(rx) = self.daemon.unregister(&self.fullname) {
            let _ = rx.recv_timeout(Duration::from_millis(800));
        }
        if let Ok(rx) = self.daemon.shutdown() {
            let _ = rx.recv_timeout(Duration::from_millis(300));
        }
        tracing::info!("mDNS: stopped advertising {}", self.fullname);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_never_contains_a_token_and_has_spec_keys() {
        let txt = txt_records("laptop", false);
        let keys: Vec<&str> = txt.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["v", "kind", "name", "tls"]);
        assert_eq!(txt[0].1, "1");
        assert_eq!(txt[1].1, "clowd");
        assert_eq!(txt[3].1, "0");
        assert!(!keys.contains(&"token"));
        let long = "é".repeat(300);
        let txt = txt_records(&long, true);
        assert!(txt[2].1.len() <= 200);
        assert_eq!(txt[3].1, "1");
    }

    #[test]
    fn host_names_are_valid_labels() {
        assert_eq!(
            mdns_host_name("ds-social-box"),
            "clowd-ds-social-box.local."
        );
        assert_eq!(
            mdns_host_name("Dip's MacBook Pro"),
            "clowd-dip-s-macbook-pro.local."
        );
        assert_eq!(mdns_host_name("???"), "clowd-host.local.");
        let long = mdns_host_name(&"a".repeat(100));
        assert!(long.len() <= MAX_LABEL + ".local.".len());
    }
}
