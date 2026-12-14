import 'dart:async';
import 'dart:convert';

import 'package:clowd_companion/core/providers.dart';
import 'package:clowd_companion/core/storage/json_store.dart';
import 'package:clowd_companion/core/storage/token_store.dart';
import 'package:clowd_companion/features/pairing/discovery.dart';
import 'package:clowd_companion/features/servers/paired_server.dart';
import 'package:clowd_companion/features/servers/server_kind.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const testBaseUrl = 'http://192.168.1.20:11435';
const testToken = 'test-token';

class FakeDiscovery implements DiscoveryService {
  FakeDiscovery([this.servers = const []]);
  final List<DiscoveredServer> servers;
  @override
  Stream<List<DiscoveredServer>> watch() => Stream.value(servers);
}

/// A fake clowd server: `/health`, `/v1/models` and a streaming
/// `/v1/chat/completions` that replies with [replyChunks].
class FakeServer {
  FakeServer({
    this.replyChunks = const ['Hello', ' from', ' **clowd**!'],
    this.requireToken = testToken,
    this.models = const ['qwen2.5-0.5b', 'llama3.2-1b'],
  });

  List<String> replyChunks;
  String requireToken;
  List<String> models;
  final requests = <Map<String, dynamic>>[];
  bool online = true;

  /// If set, chat requests wait for this before streaming.
  Completer<void>? gate;

  http.Client get client => MockClient.streaming((req, body) async {
    if (!online) throw http.ClientException('Connection refused');
    final path = req.url.path;
    if (path == '/health') {
      return _json({
        'status': 'ok',
        'kind': 'clowd',
        'version': '0.9.0-test',
        'model_loaded': true,
      });
    }
    if (req.headers['Authorization'] != 'Bearer $requireToken') {
      return _json({
        'error': {'message': 'unauthorized'},
      }, 401);
    }
    if (path == '/v1/models') {
      return _json({
        'object': 'list',
        'data': [
          for (final m in models) {'id': m, 'object': 'model'},
        ],
      });
    }
    if (path == '/v1/chat/completions') {
      requests.add(
        jsonDecode(await utf8.decodeStream(body)) as Map<String, dynamic>,
      );
      await gate?.future;
      final events = [
        for (final c in replyChunks)
          'data: ${jsonEncode({
            'choices': [
              {
                'delta': {'content': c},
              },
            ],
          })}\n\n',
        'data: [DONE]\n\n',
      ];
      return http.StreamedResponse(
        Stream.fromIterable(events.map(utf8.encode)),
        200,
        headers: {'content-type': 'text/event-stream'},
      );
    }
    return _json({'error': 'not found'}, 404);
  });

  static http.StreamedResponse _json(Object body, [int status = 200]) =>
      http.StreamedResponse(
        Stream.value(utf8.encode(jsonEncode(body))),
        status,
        headers: {'content-type': 'application/json'},
      );
}

PairedServer testServer({String id = 'srv1', String? lastModel}) =>
    PairedServer(
      id: id,
      name: 'Studio PC',
      kind: ServerKind.clowd,
      urls: const [testBaseUrl],
      pairedAt: DateTime(2026, 12, 1),
      lastModel: lastModel,
    );

/// Seeds a store with paired servers and returns provider overrides that
/// isolate the app from disk, keychain, network and mDNS.
Future<List<Override>> testOverrides({
  required FakeServer server,
  MemoryJsonStore? store,
  MemoryTokenStore? tokens,
  List<PairedServer> servers = const [],
  List<DiscoveredServer> discovered = const [],
}) async {
  final s = store ?? MemoryJsonStore();
  final t = tokens ?? MemoryTokenStore();
  if (servers.isNotEmpty) {
    await s.write('servers.json', [for (final x in servers) x.toJson()]);
    for (final x in servers) {
      await t.write(x.id, testToken);
    }
  }
  return [
    jsonStoreProvider.overrideWithValue(s),
    tokenStoreProvider.overrideWithValue(t),
    httpClientProvider.overrideWithValue(server.client),
    networkChangesProvider.overrideWithValue(const Stream<bool>.empty()),
    discoveryServiceProvider.overrideWithValue(FakeDiscovery(discovered)),
  ];
}
