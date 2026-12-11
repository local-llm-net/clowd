//! Local network interface detection.
//!
//! The phone needs an address on the same LAN, so the pairing link lists the
//! machine's real LAN IPv4 addresses and skips loopback, link-local,
//! Tailscale/CGNAT and the virtual interfaces that container runtimes,
//! hypervisors and VPNs create (their addresses are unreachable from a phone).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::Serialize;

/// A LAN address of this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanAddress {
    /// OS interface name (`wlp3s0`, `en0`, `Wi-Fi`).
    pub interface: String,
    pub ip: Ipv4Addr,
}

/// One address of one interface, as reported by the OS.
#[derive(Debug, Clone)]
pub struct InterfaceAddr {
    pub name: String,
    pub ip: IpAddr,
    pub up: bool,
}

/// Interface name prefixes that are virtual (containers, VMs, VPN tunnels).
const VIRTUAL_PREFIXES: &[&str] = &[
    "docker",
    "br-",
    "veth",
    "virbr",
    "vnet",
    "vmnet",
    "vboxnet",
    "lxc",
    "lxdbr",
    "incusbr",
    "podman",
    "cni",
    "flannel",
    "cali",
    "cilium",
    "kube",
    "weave",
    "tailscale",
    "ts",
    "utun",
    "tun",
    "tap",
    "wg",
    "zt",
    "ipsec",
    "ppp",
    "gif",
    "stf",
    "awdl",
    "llw",
    "anpi",
    "ap",
    "bridge",
];

/// Substrings that mark virtual adapters on Windows, whose interface names
/// are friendly names ("vEthernet (WSL)", "VirtualBox Host-Only Network").
const VIRTUAL_SUBSTRINGS: &[&str] = &[
    "vethernet",
    "virtualbox",
    "vmware",
    "hyper-v",
    "docker",
    "wsl",
    "loopback",
    "tailscale",
    "zerotier",
    "wireguard",
    "openvpn",
    "tap-windows",
    "bluetooth",
];

/// Whether `name` looks like a virtual, container, VM or VPN interface.
pub fn is_virtual_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let prefix_hit = VIRTUAL_PREFIXES.iter().any(|p| {
        lower.starts_with(p)
            && match *p {
                // Short prefixes only count when followed by a digit or
                // separator, so "tsunami0" or "apple0" don't match "ts"/"ap".
                "ts" | "ap" | "tun" | "tap" | "wg" | "zt" | "gif" | "stf" | "llw" => lower
                    [p.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| c.is_ascii_digit() || c == '-' || c == '_'),
                _ => true,
            }
    });
    prefix_hit || VIRTUAL_SUBSTRINGS.iter().any(|s| lower.contains(s))
}

/// 100.64.0.0/10: carrier-grade NAT, which is where Tailscale IPv4s live.
pub fn is_cgnat_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 100 && (o[1] & 0xC0) == 64
}

/// fd7a:115c:a1e0::/48: Tailscale's IPv6 ULA prefix.
pub fn is_tailscale_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
}

/// Whether `ip` is in a Tailscale range.
pub fn is_tailscale_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_cgnat_v4(v4),
        IpAddr::V6(v6) => is_tailscale_v6(v6),
    }
}

/// Sort key: home/office ranges first (192.168, 10, 172.16/12), then
/// anything else that survived filtering.
fn preference(ip: Ipv4Addr) -> u8 {
    let o = ip.octets();
    match o {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        [172, b, ..] if (16..32).contains(&b) => 2,
        _ => 3,
    }
}

/// Keep the addresses a phone on the same network could reach.
pub fn filter_lan(addrs: &[InterfaceAddr]) -> Vec<LanAddress> {
    let mut out: Vec<LanAddress> = addrs
        .iter()
        .filter(|a| a.up)
        .filter_map(|a| match a.ip {
            IpAddr::V4(ip) => Some((a, ip)),
            IpAddr::V6(_) => None,
        })
        .filter(|(a, ip)| {
            !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !ip.is_broadcast()
                && !is_cgnat_v4(*ip)
                && !is_virtual_interface(&a.name)
        })
        .map(|(a, ip)| LanAddress {
            interface: a.name.clone(),
            ip,
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    out.retain(|a| seen.insert(a.ip));
    // Stable: OS order is kept within each preference class.
    out.sort_by_key(|a| preference(a.ip));
    out
}

/// Every address of every interface on this machine.
pub fn interface_addrs() -> Vec<InterfaceAddr> {
    match if_addrs::get_if_addrs() {
        Ok(list) => list
            .into_iter()
            .map(|i| InterfaceAddr {
                up: !matches!(i.oper_status, if_addrs::IfOperStatus::Down),
                ip: i.ip(),
                name: i.name,
            })
            .collect(),
        Err(e) => {
            tracing::warn!("Could not list network interfaces: {}", e);
            Vec::new()
        }
    }
}

/// This machine's LAN IPv4 addresses, best first.
pub fn lan_ipv4_addresses() -> Vec<LanAddress> {
    filter_lan(&interface_addrs())
}

/// Tailscale addresses found on local interfaces (fallback when the
/// `tailscale` CLI is not available).
pub fn tailscale_interface_ips() -> Vec<IpAddr> {
    interface_addrs()
        .into_iter()
        .filter(|a| a.up && is_tailscale_ip(a.ip))
        .map(|a| a.ip)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(name: &str, ip: &str) -> InterfaceAddr {
        InterfaceAddr {
            name: name.into(),
            ip: ip.parse().unwrap(),
            up: true,
        }
    }

    #[test]
    fn virtual_interfaces_are_recognised() {
        for n in [
            "docker0",
            "br-a62f5635fa73",
            "veth8cf56f4",
            "virbr0",
            "vboxnet0",
            "vmnet8",
            "tailscale0",
            "utun3",
            "tun0",
            "wg0",
            "zt5u4abc",
            "lxdbr0",
            "cni0",
            "bridge100",
            "awdl0",
            "vEthernet (WSL)",
            "VirtualBox Host-Only Network",
            "VMware Network Adapter VMnet1",
        ] {
            assert!(is_virtual_interface(n), "{n} should be virtual");
        }
        for n in [
            "wlp3s0f0", "enp2s0", "eth0", "en0", "en1", "Wi-Fi", "Ethernet", "wlan0",
        ] {
            assert!(!is_virtual_interface(n), "{n} should be physical");
        }
    }

    #[test]
    fn tailscale_ranges() {
        assert!(is_tailscale_ip("100.94.157.51".parse().unwrap()));
        assert!(is_tailscale_ip("100.64.0.1".parse().unwrap()));
        assert!(is_tailscale_ip("100.127.255.254".parse().unwrap()));
        assert!(!is_tailscale_ip("100.128.0.1".parse().unwrap()));
        assert!(!is_tailscale_ip("100.63.255.255".parse().unwrap()));
        assert!(is_tailscale_ip(
            "fd7a:115c:a1e0::8a32:9d35".parse().unwrap()
        ));
        assert!(!is_tailscale_ip("fd7a:115c:a1e1::1".parse().unwrap()));
    }

    #[test]
    fn lan_filter_keeps_only_reachable_ipv4() {
        let mut down = a("enp2s0", "192.168.1.9");
        down.up = false;
        let addrs = vec![
            a("lo", "127.0.0.1"),
            a("lo", "::1"),
            down,
            a("eth1", "203.0.113.7"),
            a("wlp3s0f0", "192.168.68.65"),
            a("wlp3s0f0", "fe80::dfad:ebc9:cd11:990"),
            a("tailscale0", "100.94.157.51"),
            a("eth9", "100.100.1.1"),
            a("br-3e30a19b2a53", "172.30.0.1"),
            a("docker0", "172.17.0.1"),
            a("eth2", "169.254.10.10"),
            a("eth0", "10.0.0.5"),
            a("wlp3s0f0", "192.168.68.65"),
        ];
        let lan = filter_lan(&addrs);
        let ips: Vec<String> = lan.iter().map(|l| l.ip.to_string()).collect();
        assert_eq!(ips, vec!["192.168.68.65", "10.0.0.5", "203.0.113.7"]);
        assert_eq!(lan[0].interface, "wlp3s0f0");
    }
}
