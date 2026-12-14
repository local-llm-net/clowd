import 'dart:io';

/// How the phone reaches a server, derived from the base URL.
enum RouteKind {
  lan('Local network'),
  tailscaleEncrypted('Tailscale (encrypted)'),
  tailscale('Tailscale'),
  thisDevice('This device'),
  other('Direct');

  const RouteKind(this.label);
  final String label;

  static RouteKind classify(String baseUrl) {
    final Uri uri;
    try {
      uri = Uri.parse(baseUrl);
    } on FormatException {
      return RouteKind.other;
    }
    final host = uri.host.toLowerCase();
    final https = uri.scheme.toLowerCase() == 'https';
    if (host.endsWith('.ts.net') || _isTailscaleIp(host)) {
      return https ? RouteKind.tailscaleEncrypted : RouteKind.tailscale;
    }
    if (host == 'localhost' || _isLoopback(host)) return RouteKind.thisDevice;
    if (host.endsWith('.local') || !host.contains('.') || _isPrivateIp(host)) {
      return RouteKind.lan;
    }
    return RouteKind.other;
  }

  static bool _isTailscaleIp(String host) {
    final ip = InternetAddress.tryParse(host);
    if (ip == null) return false;
    if (ip.type == InternetAddressType.IPv4) {
      // CGNAT range 100.64.0.0/10 used by Tailscale.
      final b = ip.rawAddress;
      return b[0] == 100 && (b[1] & 0xC0) == 64;
    }
    // Tailscale IPv6 ULA prefix fd7a:115c:a1e0::/48.
    return host.startsWith('fd7a:115c:a1e0:');
  }

  static bool _isLoopback(String host) =>
      InternetAddress.tryParse(host)?.isLoopback ?? false;

  static bool _isPrivateIp(String host) {
    final ip = InternetAddress.tryParse(host);
    if (ip == null) return false;
    final b = ip.rawAddress;
    if (ip.type == InternetAddressType.IPv4) {
      return b[0] == 10 ||
          (b[0] == 172 && b[1] >= 16 && b[1] <= 31) ||
          (b[0] == 192 && b[1] == 168) ||
          (b[0] == 169 && b[1] == 254);
    }
    return ip.isLinkLocal || (b[0] & 0xFE) == 0xFC; // fe80::/10, fc00::/7
  }
}
