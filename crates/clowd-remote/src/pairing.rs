//! Pairing link (shared pairing spec v1) and its QR code.
//!
//! ```text
//! localllm://pair?v=1&kind=clowd&name=<name>&token=<token>&u=<base url>&u=<...>
//! ```
//!
//! One `u` per reachable base URL, best first: LAN URLs, then the Tailscale
//! MagicDNS HTTPS URL (when `tailscale serve` is active for Clowd), then the
//! Tailscale IP URL. Base URLs have no trailing slash and no `/v1`. Every
//! value is percent-encoded as a URI component.

use std::net::Ipv4Addr;

use base64::Engine as _;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

/// Pairing spec version.
pub const PAIRING_VERSION: u32 = 1;
/// The `kind` this app advertises.
pub const KIND: &str = "clowd";

/// Everything except RFC 3986 unreserved characters (`A-Z a-z 0-9 - . _ ~`).
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Percent-encode a URI component.
pub fn encode_component(s: &str) -> String {
    utf8_percent_encode(s, COMPONENT).to_string()
}

/// What can be reached, used to order the base URLs.
#[derive(Debug, Clone, Default)]
pub struct Reachability<'a> {
    /// Local network mode on: LAN addresses, best first.
    pub lan: &'a [Ipv4Addr],
    /// Tailscale mode on and `tailscale serve` maps HTTPS:443 to Clowd:
    /// `https://host.tailnet.ts.net`.
    pub tailscale_https: Option<&'a str>,
    /// Tailscale mode on: this node's Tailscale IPv4.
    pub tailscale_ip: Option<Ipv4Addr>,
}

/// Base URLs in spec order, without duplicates, trailing slashes or `/v1`.
pub fn base_urls(port: u16, r: &Reachability<'_>) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let mut push = |u: String| {
        let u = u.trim_end_matches('/').to_string();
        if !u.is_empty() && !urls.contains(&u) {
            urls.push(u);
        }
    };
    for ip in r.lan {
        push(format!("http://{}:{}", ip, port));
    }
    if let Some(https) = r.tailscale_https {
        push(https.to_string());
    }
    if let Some(ip) = r.tailscale_ip {
        push(format!("http://{}:{}", ip, port));
    }
    urls
}

/// Build the `localllm://pair` URI.
pub fn pairing_uri(name: &str, token: &str, urls: &[String]) -> String {
    let mut uri = format!(
        "localllm://pair?v={}&kind={}&name={}&token={}",
        PAIRING_VERSION,
        KIND,
        encode_component(name),
        encode_component(token)
    );
    for u in urls {
        uri.push_str("&u=");
        uri.push_str(&encode_component(u));
    }
    uri
}

/// The QR code for `data` as an SVG document (dark modules on white, with
/// the standard quiet zone so phone cameras pick it up in dark themes too).
pub fn qr_svg(data: &str) -> Result<String, qrcode::types::QrError> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::with_error_correction_level(data, qrcode::EcLevel::M)?;
    Ok(code
        .render::<svg::Color<'_>>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

/// The QR code as a `data:image/svg+xml;base64,...` URL for an `<img>`.
pub fn qr_svg_data_url(data: &str) -> Result<String, qrcode::types::QrError> {
    let svg = qr_svg(data)?;
    Ok(format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_are_encoded() {
        assert_eq!(encode_component("abc-._~XYZ09"), "abc-._~XYZ09");
        assert_eq!(
            encode_component("http://192.168.1.5:11435"),
            "http%3A%2F%2F192.168.1.5%3A11435"
        );
        assert_eq!(
            encode_component("Dip's Mac & PC"),
            "Dip%27s%20Mac%20%26%20PC"
        );
        assert_eq!(encode_component("café"), "caf%C3%A9");
        assert_eq!(encode_component("a+b=c?d#e"), "a%2Bb%3Dc%3Fd%23e");
    }

    #[test]
    fn urls_are_ordered_lan_then_https_then_tailscale_ip() {
        let lan = ["192.168.1.5".parse().unwrap(), "10.0.0.7".parse().unwrap()];
        let r = Reachability {
            lan: &lan,
            tailscale_https: Some("https://laptop.example-tailnet.ts.net/"),
            tailscale_ip: Some("100.101.102.103".parse().unwrap()),
        };
        assert_eq!(
            base_urls(11435, &r),
            vec![
                "http://192.168.1.5:11435",
                "http://10.0.0.7:11435",
                "https://laptop.example-tailnet.ts.net",
                "http://100.101.102.103:11435",
            ]
        );
        // Tailscale only, no serve.
        let r = Reachability {
            tailscale_ip: Some("100.101.102.103".parse().unwrap()),
            ..Default::default()
        };
        assert_eq!(base_urls(8080, &r), vec!["http://100.101.102.103:8080"]);
        assert!(base_urls(1, &Reachability::default()).is_empty());
    }

    #[test]
    fn pairing_uri_matches_the_spec() {
        let urls = vec![
            "http://192.168.1.5:11435".to_string(),
            "https://laptop.example-tailnet.ts.net".to_string(),
            "http://100.101.102.103:11435".to_string(),
        ];
        let uri = pairing_uri("Dip's laptop", "AbC-_123", &urls);
        assert_eq!(
            uri,
            "localllm://pair?v=1&kind=clowd&name=Dip%27s%20laptop&token=AbC-_123\
             &u=http%3A%2F%2F192.168.1.5%3A11435\
             &u=https%3A%2F%2Flaptop.example-tailnet.ts.net\
             &u=http%3A%2F%2F100.101.102.103%3A11435"
        );
        assert_eq!(
            pairing_uri("x", "t", &[]),
            "localllm://pair?v=1&kind=clowd&name=x&token=t"
        );
    }

    #[test]
    fn qr_code_renders_as_svg_data_url() {
        let uri = pairing_uri(
            "laptop",
            "0123456789abcdefghijklmnopqrstuvwxyzABCDEFG",
            &["http://192.168.1.5:11435".to_string()],
        );
        let svg = qr_svg(&uri).unwrap();
        assert!(svg.starts_with("<?xml") || svg.starts_with("<svg"));
        assert!(svg.contains("#000000"));
        let url = qr_svg_data_url(&uri).unwrap();
        assert!(url.starts_with("data:image/svg+xml;base64,"));
    }
}
