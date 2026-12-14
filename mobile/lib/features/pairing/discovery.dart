import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:multicast_dns/multicast_dns.dart';
import 'package:nsd/nsd.dart' as nsd;

import '../servers/server_kind.dart';

/// DNS-SD service type advertised by clowd and mullama.
const kServiceType = '_localllm._tcp';

/// A server seen via mDNS. It carries no token: the user still has to pair
/// (scan the QR code or paste the token).
class DiscoveredServer {
  const DiscoveredServer({
    required this.name,
    required this.host,
    required this.port,
    this.kind = ServerKind.unknown,
    this.tls = false,
    this.version,
  });

  final String name;
  final String host;
  final int port;
  final ServerKind kind;
  final bool tls;

  /// Pairing-spec version from TXT `v`.
  final String? version;

  String get baseUrl {
    final h = host.contains(':') && !host.startsWith('[') ? '[$host]' : host;
    return '${tls ? 'https' : 'http'}://$h:$port';
  }

  /// Builds a server from DNS-SD fields; TXT keys per spec: v, kind, name, tls.
  static DiscoveredServer fromRecords({
    required String instanceName,
    required String host,
    required int port,
    required Map<String, String> txt,
  }) {
    final tls = switch (txt['tls']?.toLowerCase()) {
      '1' || 'true' || 'yes' => true,
      _ => false,
    };
    var cleanHost = host.endsWith('.')
        ? host.substring(0, host.length - 1)
        : host;
    if (cleanHost.isEmpty) cleanHost = host;
    final name = txt['name']?.trim();
    return DiscoveredServer(
      name: name == null || name.isEmpty ? instanceName : name,
      host: cleanHost,
      port: port,
      kind: ServerKind.fromWire(txt['kind']),
      tls: tls,
      version: txt['v'],
    );
  }

  @override
  bool operator ==(Object other) =>
      other is DiscoveredServer && other.baseUrl == baseUrl;

  @override
  int get hashCode => baseUrl.hashCode;
}

abstract class DiscoveryService {
  /// Emits the current set of discovered servers whenever it changes.
  Stream<List<DiscoveredServer>> watch();
}

/// Disabled discovery (tests, unsupported platforms).
class NoDiscovery implements DiscoveryService {
  const NoDiscovery();
  @override
  Stream<List<DiscoveredServer>> watch() => Stream.value(const []);
}

/// Android (NsdManager) and iOS (Bonjour, needs NSBonjourServices) via `nsd`.
/// Using the OS service avoids iOS's multicast entitlement and Android's
/// manual multicast lock.
class NsdDiscovery implements DiscoveryService {
  @override
  Stream<List<DiscoveredServer>> watch() {
    late StreamController<List<DiscoveredServer>> controller;
    nsd.Discovery? discovery;

    void emit() {
      final services = discovery?.services ?? const <nsd.Service>[];
      final found = <DiscoveredServer>{};
      for (final s in services) {
        final host = _bestHost(s);
        if (host == null || s.port == null) continue;
        found.add(
          DiscoveredServer.fromRecords(
            instanceName: s.name ?? host,
            host: host,
            port: s.port!,
            txt: {
              for (final e in (s.txt ?? const <String, Uint8List?>{}).entries)
                e.key.toLowerCase(): e.value == null
                    ? ''
                    : utf8.decode(e.value!, allowMalformed: true),
            },
          ),
        );
      }
      if (!controller.isClosed) controller.add(found.toList());
    }

    controller = StreamController<List<DiscoveredServer>>(
      onListen: () async {
        try {
          discovery = await nsd.startDiscovery(
            kServiceType,
            ipLookupType: nsd.IpLookupType.v4,
          );
          discovery!.addListener(emit);
          emit();
        } catch (e) {
          debugPrint('nsd discovery failed: $e');
          if (!controller.isClosed) controller.add(const []);
        }
      },
      onCancel: () async {
        final d = discovery;
        discovery = null;
        if (d != null) {
          d.removeListener(emit);
          try {
            await nsd.stopDiscovery(d);
          } catch (_) {}
        }
      },
    );
    return controller.stream;
  }

  static String? _bestHost(nsd.Service s) {
    final v4 = s.addresses?.where((a) => a.type == InternetAddressType.IPv4);
    if (v4 != null && v4.isNotEmpty) return v4.first.address;
    return s.host;
  }
}

/// Pure-Dart mDNS for desktop (Linux) testing.
class MdnsDiscovery implements DiscoveryService {
  MdnsDiscovery({this.interval = const Duration(seconds: 8)});
  final Duration interval;

  @override
  Stream<List<DiscoveredServer>> watch() {
    late StreamController<List<DiscoveredServer>> controller;
    MDnsClient? client;
    Timer? timer;
    final found = <DiscoveredServer>{};
    var running = false;

    Future<void> scan() async {
      final c = client;
      if (c == null || running) return;
      running = true;
      try {
        const ptrName = '$kServiceType.local';
        await for (final ptr in c.lookup<PtrResourceRecord>(
          ResourceRecordQuery.serverPointer(ptrName),
          timeout: const Duration(seconds: 3),
        )) {
          final instance = ptr.domainName;
          final txt = <String, String>{};
          await for (final t in c.lookup<TxtResourceRecord>(
            ResourceRecordQuery.text(instance),
            timeout: const Duration(seconds: 2),
          )) {
            for (final line in t.text.split('\n')) {
              final eq = line.indexOf('=');
              if (eq > 0) {
                txt[line.substring(0, eq).toLowerCase()] = line.substring(
                  eq + 1,
                );
              }
            }
          }
          await for (final srv in c.lookup<SrvResourceRecord>(
            ResourceRecordQuery.service(instance),
            timeout: const Duration(seconds: 2),
          )) {
            var host = srv.target;
            await for (final a in c.lookup<IPAddressResourceRecord>(
              ResourceRecordQuery.addressIPv4(srv.target),
              timeout: const Duration(seconds: 2),
            )) {
              host = a.address.address;
              break;
            }
            final label = instance.split('.$kServiceType').first;
            found.add(
              DiscoveredServer.fromRecords(
                instanceName: label,
                host: host,
                port: srv.port,
                txt: txt,
              ),
            );
            if (!controller.isClosed) controller.add(found.toList());
          }
        }
      } catch (e) {
        debugPrint('mdns scan failed: $e');
      } finally {
        running = false;
        if (!controller.isClosed) controller.add(found.toList());
      }
    }

    controller = StreamController<List<DiscoveredServer>>(
      onListen: () async {
        try {
          client = MDnsClient();
          await client!.start(interfacesFactory: _lanInterfaces);
          unawaited(scan());
          timer = Timer.periodic(interval, (_) => scan());
        } catch (e) {
          debugPrint('mdns unavailable: $e');
          if (!controller.isClosed) controller.add(const []);
        }
      },
      onCancel: () {
        timer?.cancel();
        client?.stop();
        client = null;
      },
    );
    return controller.stream;
  }
}

/// Real LAN interfaces only: joining the mDNS group on container/VPN
/// bridges fails (ENOBUFS) on many desktops and finds nothing useful.
Future<Iterable<NetworkInterface>> _lanInterfaces(
  InternetAddressType type,
) async {
  const skip = [
    'lo',
    'docker',
    'veth',
    'br-',
    'virbr',
    'tailscale',
    'tun',
    'wg',
    'zt',
    'vmnet',
    'vboxnet',
  ];
  final all = await NetworkInterface.list(type: type);
  return all.where((i) => !skip.any((p) => i.name.startsWith(p)));
}

final discoveryServiceProvider = Provider<DiscoveryService>((ref) {
  if (kIsWeb) return const NoDiscovery();
  if (Platform.isAndroid || Platform.isIOS || Platform.isMacOS) {
    return NsdDiscovery();
  }
  return MdnsDiscovery();
});

final discoveredServersProvider =
    StreamProvider.autoDispose<List<DiscoveredServer>>(
      (ref) => ref.watch(discoveryServiceProvider).watch(),
    );
