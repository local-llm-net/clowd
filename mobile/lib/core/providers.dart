import 'dart:async';
import 'dart:io';
import 'dart:math';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';

import 'net/route_prober.dart';
import 'storage/json_store.dart';
import 'storage/token_store.dart';

/// Shared HTTP client. A connect timeout keeps dead routes from hanging.
final httpClientProvider = Provider<http.Client>((ref) {
  final inner = HttpClient()
    ..connectionTimeout = const Duration(seconds: 5)
    ..idleTimeout = const Duration(seconds: 15);
  final client = IOClient(inner);
  ref.onDispose(client.close);
  return client;
});

/// Overridden in `main()` with the app-support directory (and in tests).
final jsonStoreProvider = Provider<JsonStore>(
  (ref) => throw UnimplementedError('jsonStoreProvider must be overridden'),
);

/// Overridden in `main()` (secure storage) and in tests (memory).
final tokenStoreProvider = Provider<TokenStore>(
  (ref) => throw UnimplementedError('tokenStoreProvider must be overridden'),
);

final routeProberProvider = Provider<RouteProber>(
  (ref) => RouteProber(httpClient: ref.watch(httpClientProvider)),
);

/// Emits whenever the network changes (Wi-Fi <-> cellular, VPN up/down...).
/// The value is false when the device reports no connectivity at all.
final networkChangesProvider = Provider<Stream<bool>>((ref) {
  try {
    return Connectivity().onConnectivityChanged
        .map((results) => !results.every((r) => r == ConnectivityResult.none))
        .handleError((Object e) => debugPrint('connectivity: $e'));
  } catch (e) {
    debugPrint('connectivity unavailable: $e');
    return const Stream.empty();
  }
});

/// Random URL-safe id (no uuid dependency needed).
String newId() {
  const chars = 'abcdefghijklmnopqrstuvwxyz0123456789';
  return String.fromCharCodes(
    List.generate(16, (_) => chars.codeUnitAt(_random.nextInt(chars.length))),
  );
}

final _random = Random.secure();
