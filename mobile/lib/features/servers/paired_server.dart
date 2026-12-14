import 'server_kind.dart';

/// A server this phone has been paired with. The bearer token is stored
/// separately in secure storage (see `TokenStore`).
class PairedServer {
  const PairedServer({
    required this.id,
    required this.name,
    required this.kind,
    required this.urls,
    required this.pairedAt,
    this.lastGoodUrl,
    this.lastModel,
    this.version,
  });

  final String id;
  final String name;
  final ServerKind kind;

  /// Base URLs in preference order.
  final List<String> urls;
  final DateTime pairedAt;

  /// URL that answered most recently (used to reconnect quickly).
  final String? lastGoodUrl;

  /// Model last picked for this server; default for new chats.
  final String? lastModel;

  /// Server version from the last successful `/health`.
  final String? version;

  PairedServer copyWith({
    String? name,
    ServerKind? kind,
    List<String>? urls,
    String? lastGoodUrl,
    String? lastModel,
    String? version,
  }) => PairedServer(
    id: id,
    name: name ?? this.name,
    kind: kind ?? this.kind,
    urls: urls ?? this.urls,
    pairedAt: pairedAt,
    lastGoodUrl: lastGoodUrl ?? this.lastGoodUrl,
    lastModel: lastModel ?? this.lastModel,
    version: version ?? this.version,
  );

  Map<String, dynamic> toJson() => {
    'id': id,
    'name': name,
    'kind': kind.wire,
    'urls': urls,
    'pairedAt': pairedAt.toIso8601String(),
    'lastGoodUrl': ?lastGoodUrl,
    'lastModel': ?lastModel,
    'version': ?version,
  };

  static PairedServer? fromJson(Object? json) {
    if (json is! Map<String, dynamic>) return null;
    final id = json['id'];
    final urls = json['urls'];
    if (id is! String || urls is! List || urls.isEmpty) return null;
    return PairedServer(
      id: id,
      name: json['name'] as String? ?? 'Server',
      kind: ServerKind.fromWire(json['kind'] as String?),
      urls: urls.whereType<String>().toList(),
      pairedAt:
          DateTime.tryParse(json['pairedAt'] as String? ?? '') ??
          DateTime.now(),
      lastGoodUrl: json['lastGoodUrl'] as String?,
      lastModel: json['lastModel'] as String?,
      version: json['version'] as String?,
    );
  }
}
