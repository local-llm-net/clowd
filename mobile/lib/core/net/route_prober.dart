import 'dart:async';

import 'package:http/http.dart' as http;

import '../api/llm_client.dart';

class ProbeResult {
  const ProbeResult({required this.url, required this.health});
  final String url;
  final HealthInfo health;
}

/// Picks the best reachable base URL for a server.
///
/// All candidate URLs are probed with `GET /health` in parallel, each with a
/// short timeout. Earlier URLs (pairing-link preference order: LAN, then
/// Tailscale MagicDNS https, then Tailscale IP) win over later ones, so a
/// later success only "wins" once every earlier candidate has failed.
///
/// The exception is [lastGood]: if the URL that worked last time answers,
/// we wait at most [lastGoodGrace] for a more preferred URL before using it.
/// That keeps reconnecting fast when, say, the LAN address is unroutable and
/// would otherwise burn the full timeout.
class RouteProber {
  RouteProber({
    required this.httpClient,
    this.timeout = const Duration(milliseconds: 2500),
    this.lastGoodGrace = const Duration(milliseconds: 400),
  });

  final http.Client httpClient;
  final Duration timeout;
  final Duration lastGoodGrace;

  /// Returns the chosen route, or null if no URL answered.
  Future<ProbeResult?> probe(List<String> urls, {String? lastGood}) async {
    if (urls.isEmpty) return null;
    final results = List<ProbeResult?>.filled(urls.length, null);
    final done = List<bool>.filled(urls.length, false);
    final completer = Completer<ProbeResult?>();
    Timer? graceTimer;

    ProbeResult? bestSettled() {
      for (var i = 0; i < urls.length; i++) {
        if (!done[i]) return null; // a more preferred URL is still pending
        if (results[i] != null) return results[i];
      }
      return null;
    }

    void evaluate() {
      if (completer.isCompleted) return;
      final best = bestSettled();
      if (best != null) {
        completer.complete(best);
        return;
      }
      if (done.every((d) => d)) {
        completer.complete(null);
        return;
      }
      final lastGoodIndex = lastGood == null ? -1 : urls.indexOf(lastGood);
      if (lastGoodIndex >= 0 &&
          results[lastGoodIndex] != null &&
          graceTimer == null) {
        graceTimer = Timer(lastGoodGrace, () {
          if (completer.isCompleted) return;
          // Prefer any earlier success that arrived during the grace period.
          for (var i = 0; i < lastGoodIndex; i++) {
            if (results[i] != null) {
              completer.complete(results[i]);
              return;
            }
          }
          completer.complete(results[lastGoodIndex]);
        });
      }
    }

    for (var i = 0; i < urls.length; i++) {
      final index = i;
      final client = LlmClient(
        httpClient: httpClient,
        baseUrl: urls[index],
        token: '',
      );
      unawaited(
        client
            .health(timeout: timeout)
            .then<ProbeResult?>(
              (h) => ProbeResult(url: urls[index], health: h),
              onError: (Object _) => null,
            )
            .then((r) {
              results[index] = r;
              done[index] = true;
              evaluate();
            }),
      );
    }

    try {
      return await completer.future;
    } finally {
      graceTimer?.cancel();
    }
  }
}
