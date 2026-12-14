/// Parsing for the shared pairing link (spec v1):
///
/// `localllm://pair?v=1&kind=clowd|mullama&name=<display name>&token=<token>&u=<base url>&u=<...>`
///
/// `u` values are in preference order (LAN http first, then Tailscale https
/// MagicDNS, then Tailscale IP http). Base URLs carry no trailing slash and
/// no `/v1`, but we normalise defensively anyway.
library;

import '../servers/server_kind.dart';

/// Highest pairing-spec version this build understands.
const int kPairingSpecVersion = 1;

class PairingException implements Exception {
  const PairingException(this.message, {this.needsAppUpdate = false});

  /// Human-friendly, ready to show in the UI.
  final String message;

  /// True when the link comes from a newer server than this app supports.
  final bool needsAppUpdate;

  @override
  String toString() => 'PairingException: $message';
}

class PairingInfo {
  const PairingInfo({
    required this.kind,
    required this.name,
    required this.token,
    required this.urls,
  });

  final ServerKind kind;
  final String name;
  final String token;

  /// Normalised base URLs in preference order (never empty).
  final List<String> urls;

  /// Parses [input] (QR payload or pasted text). Throws [PairingException].
  ///
  /// Leading/trailing whitespace and surrounding quotes or angle brackets are
  /// tolerated, as is a link embedded in a longer pasted message.
  static PairingInfo parse(String input) {
    final text = _extractLink(input);
    if (text == null) {
      throw const PairingException(
        "That doesn't look like a pairing link. It should start with localllm://pair",
      );
    }
    final Uri uri;
    try {
      uri = Uri.parse(text);
    } on FormatException {
      throw const PairingException('The pairing link is malformed.');
    }
    if (uri.scheme.toLowerCase() != 'localllm' ||
        uri.host.toLowerCase() != 'pair') {
      throw const PairingException(
        "That doesn't look like a pairing link. It should start with localllm://pair",
      );
    }

    final Map<String, List<String>> params;
    try {
      params = uri.queryParametersAll;
    } on FormatException {
      throw const PairingException('The pairing link is malformed.');
    }
    String? single(String key) {
      final values = params[key];
      if (values == null || values.isEmpty) return null;
      final v = values.first.trim();
      return v.isEmpty ? null : v;
    }

    final versionText = single('v');
    if (versionText == null) {
      throw const PairingException(
        'The pairing link is missing its version (v=).',
      );
    }
    final version = int.tryParse(versionText);
    if (version == null || version < 1) {
      throw const PairingException('The pairing link has an invalid version.');
    }
    if (version != kPairingSpecVersion) {
      throw PairingException(
        version > kPairingSpecVersion
            ? 'This pairing link needs a newer version of Clowd Companion. '
                  'Please update the app and try again.'
            : 'This pairing link uses an unsupported version ($version).',
        needsAppUpdate: version > kPairingSpecVersion,
      );
    }

    final kind = ServerKind.fromWire(single('kind'));
    if (kind == ServerKind.unknown) {
      throw PairingException(
        single('kind') == null
            ? 'The pairing link does not say what kind of server it is.'
            : 'Unsupported server type "${single('kind')}". '
                  'Clowd Companion works with clowd and mullama.',
      );
    }

    // Tokens are opaque: decode them without the form-encoding rule that
    // turns a literal '+' into a space.
    final token = _rawParam(uri.query, 'token');
    if (token == null) {
      throw const PairingException('The pairing link has no access token.');
    }
    if (token.contains(RegExp(r'[\s\x00-\x1f]'))) {
      throw const PairingException(
        'The access token contains invalid characters.',
      );
    }

    final urls = <String>[];
    String? firstBadUrl;
    for (final raw in params['u'] ?? const <String>[]) {
      // Pairing links always carry full URLs; don't guess a scheme here.
      final normalised = raw.contains('://') ? normaliseBaseUrl(raw) : null;
      if (normalised == null) {
        firstBadUrl ??= raw;
        continue;
      }
      if (!urls.contains(normalised)) urls.add(normalised);
    }
    if (urls.isEmpty) {
      throw PairingException(
        firstBadUrl == null
            ? 'The pairing link has no server address.'
            : 'The server address "$firstBadUrl" is not a valid http(s) URL.',
      );
    }

    final name = single('name') ?? Uri.parse(urls.first).host;
    return PairingInfo(kind: kind, name: name, token: token, urls: urls);
  }

  static String? _rawParam(String query, String key) {
    for (final part in query.split('&')) {
      final eq = part.indexOf('=');
      final k = eq == -1 ? part : part.substring(0, eq);
      if (k != key) continue;
      final raw = eq == -1 ? '' : part.substring(eq + 1);
      String value;
      try {
        value = Uri.decodeComponent(raw);
      } on ArgumentError {
        value = raw;
      }
      value = value.trim();
      return value.isEmpty ? null : value;
    }
    return null;
  }

  /// Finds the `localllm://...` link inside [input], or returns null.
  static String? _extractLink(String input) {
    final match = RegExp(
      r'localllm://\S+',
      caseSensitive: false,
    ).firstMatch(input.trim());
    if (match == null) return null;
    var link = match.group(0)!;
    // Strip trailing punctuation that commonly sticks to pasted links.
    link = link.replaceFirst(RegExp(r'''[>"'\)\]\.,;]+$'''), '');
    return link;
  }

  @override
  String toString() =>
      'PairingInfo(kind: ${kind.wire}, name: $name, urls: $urls, token: <redacted>)';
}

/// Normalises a server base URL: requires http/https and a host, strips any
/// query/fragment, trailing slashes and a trailing `/v1`. Returns null if
/// the value is not usable.
String? normaliseBaseUrl(String raw) {
  var text = raw.trim();
  if (text.isEmpty) return null;
  if (!text.contains('://')) text = 'http://$text';
  final Uri uri;
  try {
    uri = Uri.parse(text);
  } on FormatException {
    return null;
  }
  final scheme = uri.scheme.toLowerCase();
  if (scheme != 'http' && scheme != 'https') return null;
  if (uri.host.isEmpty) return null;
  var path = uri.path;
  while (path.endsWith('/')) {
    path = path.substring(0, path.length - 1);
  }
  if (path.toLowerCase().endsWith('/v1')) {
    path = path.substring(0, path.length - 3);
  }
  while (path.endsWith('/')) {
    path = path.substring(0, path.length - 1);
  }
  final cleaned = Uri(
    scheme: scheme,
    host: uri.host,
    port: uri.hasPort ? uri.port : null,
    path: path,
  );
  return cleaned.toString();
}
