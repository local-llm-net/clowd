enum ServerKind {
  clowd('clowd', 'Clowd'),
  mullama('mullama', 'mullama'),
  unknown('unknown', 'Server');

  const ServerKind(this.wire, this.label);

  /// Value used in pairing links, mDNS TXT records and `/health`.
  final String wire;

  /// Display label.
  final String label;

  static ServerKind fromWire(String? value) {
    final v = value?.trim().toLowerCase();
    for (final kind in ServerKind.values) {
      if (kind != ServerKind.unknown && kind.wire == v) return kind;
    }
    return ServerKind.unknown;
  }
}
