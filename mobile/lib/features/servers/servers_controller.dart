import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/api/api_exception.dart';
import '../../core/api/llm_client.dart';
import '../../core/net/route_kind.dart';
import '../../core/providers.dart';
import '../pairing/pairing_uri.dart';
import 'paired_server.dart';
import 'server_kind.dart';

const _serversFile = 'servers.json';

/// The list of paired servers (persisted as JSON; tokens live in the
/// [tokenStoreProvider]).
final serversProvider =
    AsyncNotifierProvider<ServersNotifier, List<PairedServer>>(
      ServersNotifier.new,
    );

class ServersNotifier extends AsyncNotifier<List<PairedServer>> {
  @override
  Future<List<PairedServer>> build() async {
    final json = await ref.read(jsonStoreProvider).read(_serversFile);
    if (json is! List) return [];
    return [for (final s in json) ?PairedServer.fromJson(s)];
  }

  List<PairedServer> get _current => state.value ?? const [];

  Future<void> _save(List<PairedServer> servers) async {
    state = AsyncData(servers);
    await ref.read(jsonStoreProvider).write(_serversFile, [
      for (final s in servers) s.toJson(),
    ]);
  }

  PairedServer? byId(String id) {
    for (final s in _current) {
      if (s.id == id) return s;
    }
    return null;
  }

  /// Adds (or re-pairs) a server. If a paired server shares any URL with
  /// [info], it is updated in place with the new token and URLs, so
  /// re-scanning a QR code never creates duplicates.
  Future<PairedServer> addOrUpdate(
    PairingInfo info, {
    HealthInfo? health,
    String? activeUrl,
  }) async {
    final servers = [..._current];
    final existingIndex = servers.indexWhere(
      (s) => s.urls.any(info.urls.contains),
    );
    final kind = info.kind != ServerKind.unknown
        ? info.kind
        : ServerKind.fromWire(health?.kind);
    final PairedServer server;
    if (existingIndex >= 0) {
      server = servers[existingIndex].copyWith(
        urls: info.urls,
        kind: kind == ServerKind.unknown ? null : kind,
        lastGoodUrl: activeUrl,
        version: health?.version,
      );
      servers[existingIndex] = server;
    } else {
      server = PairedServer(
        id: newId(),
        name: info.name,
        kind: kind,
        urls: info.urls,
        pairedAt: DateTime.now(),
        lastGoodUrl: activeUrl,
        version: health?.version,
      );
      servers.add(server);
    }
    await ref.read(tokenStoreProvider).write(server.id, info.token);
    await _save(servers);
    return server;
  }

  Future<void> replace(PairedServer server) async {
    final servers = [for (final s in _current) s.id == server.id ? server : s];
    await _save(servers);
  }

  Future<void> rename(String id, String name) async {
    final server = byId(id);
    if (server == null || name.trim().isEmpty) return;
    await replace(server.copyWith(name: name.trim()));
  }

  Future<void> remove(String id) async {
    await ref.read(tokenStoreProvider).delete(id);
    await _save([
      for (final s in _current)
        if (s.id != id) s,
    ]);
  }

  Future<void> rememberModel(String id, String model) async {
    final server = byId(id);
    if (server == null || server.lastModel == model) return;
    await replace(server.copyWith(lastModel: model));
  }
}

enum Reachability { unknown, probing, online, offline }

class ServerStatus {
  const ServerStatus({
    this.state = Reachability.unknown,
    this.activeUrl,
    this.health,
    this.error,
    this.checkedAt,
  });

  final Reachability state;
  final String? activeUrl;
  final HealthInfo? health;
  final String? error;
  final DateTime? checkedAt;

  RouteKind? get route =>
      activeUrl == null ? null : RouteKind.classify(activeUrl!);

  ServerStatus copyWith({Reachability? state, String? error}) => ServerStatus(
    state: state ?? this.state,
    activeUrl: activeUrl,
    health: health,
    error: error ?? this.error,
    checkedAt: checkedAt,
  );
}

/// Resolved way to talk to a server right now.
class ServerConnection {
  const ServerConnection({
    required this.server,
    required this.baseUrl,
    required this.token,
  });
  final PairedServer server;
  final String baseUrl;
  final String token;
}

/// Live reachability of every paired server: which route is active, what
/// `/health` said. Re-probes on network changes and on demand.
final serverStatusProvider =
    NotifierProvider<ServerStatusNotifier, Map<String, ServerStatus>>(
      ServerStatusNotifier.new,
    );

class ServerStatusNotifier extends Notifier<Map<String, ServerStatus>> {
  final Map<String, Future<ServerStatus>> _inFlight = {};
  Timer? _debounce;

  @override
  Map<String, ServerStatus> build() {
    // Probe newly-added servers as soon as they appear.
    ref.listen<AsyncValue<List<PairedServer>>>(serversProvider, (prev, next) {
      for (final server in next.value ?? const <PairedServer>[]) {
        if (!stateOrEmpty.containsKey(server.id)) {
          // Defer: build() must return before we start mutating state.
          unawaited(Future.microtask(() => probe(server.id)));
        }
      }
    }, fireImmediately: true);

    final sub = ref.watch(networkChangesProvider).listen((online) {
      _debounce?.cancel();
      _debounce = Timer(const Duration(milliseconds: 800), () {
        if (online) {
          unawaited(probeAll());
        } else {
          state = {
            for (final e in stateOrEmpty.entries)
              e.key: const ServerStatus(
                state: Reachability.offline,
                error: 'This device is offline.',
              ),
          };
        }
      });
    });
    ref.onDispose(() {
      sub.cancel();
      _debounce?.cancel();
    });
    return {};
  }

  Map<String, ServerStatus> get stateOrEmpty {
    try {
      return state;
    } catch (_) {
      return const {}; // read before build() completed
    }
  }

  ServerStatus statusOf(String id) => stateOrEmpty[id] ?? const ServerStatus();

  void _set(String id, ServerStatus status) {
    if (!ref.mounted) return;
    state = {...stateOrEmpty, id: status};
  }

  Future<void> probeAll() async {
    final servers = ref.read(serversProvider).value ?? const [];
    await Future.wait([for (final s in servers) probe(s.id)]);
  }

  /// Probes [id]'s URLs (deduplicating concurrent calls) and records the
  /// active route.
  Future<ServerStatus> probe(String id) =>
      _inFlight[id] ??= _probe(id).whenComplete(() {
        // Block body on purpose: returning the removed Future from this
        // callback would make whenComplete wait on itself.
        _inFlight.remove(id);
      });

  Future<ServerStatus> _probe(String id) async {
    final servers = ref.read(serversProvider.notifier);
    final server = servers.byId(id);
    if (server == null) return const ServerStatus();
    _set(id, statusOf(id).copyWith(state: Reachability.probing));
    final result = await ref
        .read(routeProberProvider)
        .probe(server.urls, lastGood: server.lastGoodUrl);
    if (!ref.mounted) return const ServerStatus();
    final ServerStatus status;
    if (result == null) {
      status = ServerStatus(
        state: Reachability.offline,
        error: const ServerUnreachableException().message,
        checkedAt: DateTime.now(),
      );
    } else {
      status = ServerStatus(
        state: Reachability.online,
        activeUrl: result.url,
        health: result.health,
        checkedAt: DateTime.now(),
      );
      final kind = ServerKind.fromWire(result.health.kind);
      final current = servers.byId(id);
      if (current != null &&
          (current.lastGoodUrl != result.url ||
              current.version != result.health.version ||
              (kind != ServerKind.unknown && current.kind != kind))) {
        try {
          await servers.replace(
            current.copyWith(
              lastGoodUrl: result.url,
              version: result.health.version,
              kind: kind == ServerKind.unknown ? null : kind,
            ),
          );
        } catch (e) {
          debugPrint('could not persist route: $e');
        }
      }
    }
    _set(id, status);
    return status;
  }

  /// Returns a usable connection, probing first if we have no live route
  /// (or [forceProbe] is set, e.g. after a request failed).
  Future<ServerConnection> connect(String id, {bool forceProbe = false}) async {
    final server = ref.read(serversProvider.notifier).byId(id);
    if (server == null) {
      throw const ServerErrorException(
        'This server was removed. Start a new chat with another server.',
      );
    }
    final token = await ref.read(tokenStoreProvider).read(id);
    if (token == null || token.isEmpty) throw const UnauthorizedException();
    var status = statusOf(id);
    if (forceProbe ||
        status.state != Reachability.online ||
        status.activeUrl == null) {
      status = await probe(id);
    }
    final url = status.activeUrl;
    if (status.state != Reachability.online || url == null) {
      throw const ServerUnreachableException();
    }
    return ServerConnection(server: server, baseUrl: url, token: token);
  }

  /// Marks a server as failing after a request error.
  void reportFailure(String id, ApiException error) {
    final current = statusOf(id);
    _set(
      id,
      ServerStatus(
        state: error is ServerUnreachableException
            ? Reachability.offline
            : current.state,
        activeUrl: error is ServerUnreachableException
            ? null
            : current.activeUrl,
        health: current.health,
        error: error.message,
        checkedAt: DateTime.now(),
      ),
    );
  }

  void forget(String id) {
    state = {...stateOrEmpty}..remove(id);
  }
}

/// `/v1/models` for a server via its active route.
final serverModelsProvider = FutureProvider.autoDispose
    .family<List<String>, String>((ref, serverId) async {
      final status = ref.read(serverStatusProvider.notifier);
      final conn = await status.connect(serverId);
      final client = LlmClient(
        httpClient: ref.read(httpClientProvider),
        baseUrl: conn.baseUrl,
        token: conn.token,
      );
      try {
        final models = await client.models();
        models.sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
        return models;
      } on ApiException catch (e) {
        status.reportFailure(serverId, e);
        rethrow;
      }
    });
