import 'dart:async';

import 'package:clowd_companion/core/net/route_kind.dart';
import 'package:clowd_companion/core/net/route_prober.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const lan = 'http://192.168.1.20:11435';
const tsDns = 'https://desktop.tail1234.ts.net';
const tsIp = 'http://100.101.102.103:11435';
const urls = [lan, tsDns, tsIp];

/// Behaviour of one fake endpoint.
class Endpoint {
  const Endpoint.ok(this.delay) : status = 200, hang = false;
  const Endpoint.fail(this.delay) : status = 500, hang = false;
  const Endpoint.hang() : delay = Duration.zero, status = 0, hang = true;
  final Duration delay;
  final int status;
  final bool hang;
}

/// Fake HTTP client: answers `/health` per base URL.
http.Client fakeNetwork(Map<String, Endpoint> endpoints, {List<String>? log}) {
  return MockClient((req) async {
    final base = '${req.url.scheme}://${req.url.authority}';
    log?.add(base);
    final ep = endpoints[base];
    if (ep == null) throw http.ClientException('No route to host');
    if (ep.hang) return Completer<http.Response>().future; // never answers
    await Future<void>.delayed(ep.delay);
    if (ep.status != 200) return http.Response('err', ep.status);
    return http.Response('{"status":"ok","kind":"clowd","version":"1.0"}', 200);
  });
}

RouteProber prober(http.Client client) => RouteProber(
  httpClient: client,
  timeout: const Duration(milliseconds: 300),
  lastGoodGrace: const Duration(milliseconds: 60),
);

void main() {
  group('RouteProber', () {
    test('probes every URL in parallel', () async {
      final log = <String>[];
      final client = fakeNetwork({
        lan: const Endpoint.ok(Duration(milliseconds: 20)),
        tsDns: const Endpoint.ok(Duration(milliseconds: 20)),
        tsIp: const Endpoint.ok(Duration(milliseconds: 20)),
      }, log: log);
      await prober(client).probe(urls);
      expect(log.toSet(), urls.toSet());
    });

    test(
      'prefers an earlier URL even when a later one answers first',
      () async {
        final client = fakeNetwork({
          lan: const Endpoint.ok(Duration(milliseconds: 80)),
          tsDns: const Endpoint.ok(Duration(milliseconds: 5)),
          tsIp: const Endpoint.ok(Duration(milliseconds: 5)),
        });
        final result = await prober(client).probe(urls);
        expect(result?.url, lan);
        expect(result?.health.kind, 'clowd');
      },
    );

    test('falls through to the next URL when earlier ones fail', () async {
      final client = fakeNetwork({
        lan: const Endpoint.fail(Duration(milliseconds: 5)),
        tsDns: const Endpoint.ok(Duration(milliseconds: 10)),
        tsIp: const Endpoint.ok(Duration(milliseconds: 5)),
      });
      expect((await prober(client).probe(urls))?.url, tsDns);
    });

    test('an unknown host (connection error) counts as a failure', () async {
      final client = fakeNetwork({
        tsIp: const Endpoint.ok(Duration(milliseconds: 5)),
      });
      expect((await prober(client).probe(urls))?.url, tsIp);
    });

    test('a hanging earlier URL is abandoned after the timeout', () async {
      final client = fakeNetwork({
        lan: const Endpoint.hang(),
        tsDns: const Endpoint.ok(Duration(milliseconds: 5)),
      });
      final sw = Stopwatch()..start();
      final result = await prober(client).probe(urls);
      sw.stop();
      expect(result?.url, tsDns);
      expect(
        sw.elapsed,
        greaterThanOrEqualTo(const Duration(milliseconds: 280)),
      );
    });

    test('returns null when nothing answers', () async {
      final client = fakeNetwork({
        lan: const Endpoint.fail(Duration(milliseconds: 5)),
        tsDns: const Endpoint.hang(),
      });
      expect(await prober(client).probe(urls), isNull);
    });

    test('returns null for an empty URL list', () async {
      expect(await prober(fakeNetwork({})).probe(const []), isNull);
    });

    test('last-good route wins after a short grace period', () async {
      final client = fakeNetwork({
        lan: const Endpoint.hang(),
        tsDns: const Endpoint.hang(),
        tsIp: const Endpoint.ok(Duration(milliseconds: 5)),
      });
      final sw = Stopwatch()..start();
      final result = await prober(client).probe(urls, lastGood: tsIp);
      sw.stop();
      expect(result?.url, tsIp);
      // Well under the 300ms timeout the hanging URLs would cost.
      expect(sw.elapsed, lessThan(const Duration(milliseconds: 250)));
    });

    test('an earlier URL answering within the grace beats last-good', () async {
      final client = fakeNetwork({
        lan: const Endpoint.ok(Duration(milliseconds: 30)),
        tsDns: const Endpoint.hang(),
        tsIp: const Endpoint.ok(Duration(milliseconds: 1)),
      });
      final result = await prober(client).probe(urls, lastGood: tsIp);
      expect(result?.url, lan);
    });

    test('ignores a last-good URL that is no longer listed', () async {
      final client = fakeNetwork({
        lan: const Endpoint.ok(Duration(milliseconds: 5)),
      });
      final result = await prober(client)
          .probe([lan], lastGood: 'http://gone:1');
      expect(result?.url, lan);
    });
  });

  group('RouteKind.classify', () {
    test('LAN addresses', () {
      for (final u in [
        'http://192.168.1.20:11435',
        'http://10.0.0.2',
        'http://172.16.5.4:80',
        'http://172.31.255.1',
        'http://desktop.local:11435',
        'http://desktop:11435',
        'http://169.254.1.1',
        'http://[fe80::1]:8080',
      ]) {
        expect(RouteKind.classify(u), RouteKind.lan, reason: u);
      }
    });

    test('Tailscale routes', () {
      expect(RouteKind.classify(tsDns), RouteKind.tailscaleEncrypted);
      expect(
        RouteKind.classify('http://box.tail1.ts.net'),
        RouteKind.tailscale,
      );
      expect(RouteKind.classify(tsIp), RouteKind.tailscale);
      expect(RouteKind.classify('http://100.64.0.1'), RouteKind.tailscale);
      expect(RouteKind.classify('http://100.127.255.254'), RouteKind.tailscale);
      expect(
        RouteKind.classify('http://[fd7a:115c:a1e0::1]:11435'),
        RouteKind.tailscale,
      );
    });

    test('labels match the UI copy', () {
      expect(RouteKind.lan.label, 'Local network');
      expect(RouteKind.tailscaleEncrypted.label, 'Tailscale (encrypted)');
      expect(RouteKind.tailscale.label, 'Tailscale');
    });

    test('other addresses', () {
      expect(RouteKind.classify('http://100.128.0.1'), RouteKind.other);
      expect(RouteKind.classify('http://172.32.0.1'), RouteKind.other);
      expect(RouteKind.classify('https://example.com'), RouteKind.other);
      expect(RouteKind.classify('http://127.0.0.1:1'), RouteKind.thisDevice);
      expect(RouteKind.classify('http://localhost:1'), RouteKind.thisDevice);
    });
  });
}
