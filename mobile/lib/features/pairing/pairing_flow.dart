import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/api/api_exception.dart';
import '../../core/api/llm_client.dart';
import '../../core/net/route_kind.dart';
import '../../core/providers.dart';
import '../../core/ui/widgets.dart';
import '../servers/paired_server.dart';
import '../servers/servers_controller.dart';
import 'pairing_uri.dart';

enum PairingOutcome { paired, savedOffline }

class PairingResult {
  const PairingResult(this.server, this.outcome);
  final PairedServer server;
  final PairingOutcome outcome;
}

/// Verifies a pairing (reachability + token) and saves it.
///
/// * Reachable and token accepted -> saved.
/// * Token rejected (401) -> [UnauthorizedException], nothing saved.
/// * Unreachable -> saved anyway when [saveIfUnreachable] (pairing at home
///   then leaving is a valid flow); otherwise [ServerUnreachableException].
Future<PairingResult> pairServer(
  ProviderContainer container,
  PairingInfo info, {
  bool saveIfUnreachable = false,
}) async {
  final probe = await container.read(routeProberProvider).probe(info.urls);
  if (probe == null) {
    if (!saveIfUnreachable) throw const ServerUnreachableException();
    final server = await container
        .read(serversProvider.notifier)
        .addOrUpdate(info);
    return PairingResult(server, PairingOutcome.savedOffline);
  }
  // /v1/models is authenticated, so this checks the token.
  final client = LlmClient(
    httpClient: container.read(httpClientProvider),
    baseUrl: probe.url,
    token: info.token,
  );
  try {
    await client.models();
  } on NoModelLoadedException {
    // Fine: paired, the user can load a model later.
  }
  final server = await container
      .read(serversProvider.notifier)
      .addOrUpdate(info, health: probe.health, activeUrl: probe.url);
  container.read(serverStatusProvider.notifier).forget(server.id);
  await container.read(serverStatusProvider.notifier).probe(server.id);
  return PairingResult(server, PairingOutcome.paired);
}

/// UI wrapper around [pairServer]: progress dialog, friendly errors, and an
/// offer to save an unreachable server. Returns the server or null.
///
/// Saving the first server swaps the onboarding screen for the home tabs,
/// unmounting [context] mid-flow; so everything needed afterwards (provider
/// container, root navigator, messenger) is captured up front.
Future<PairedServer?> runPairingFlow(
  BuildContext context,
  PairingInfo info,
) async {
  final container = ProviderScope.containerOf(context, listen: false);
  final navigator = Navigator.of(context, rootNavigator: true);
  final messenger = ScaffoldMessenger.maybeOf(context);
  final confirmed = await showModalBottomSheet<bool>(
    context: context,
    showDragHandle: true,
    isScrollControlled: true,
    builder: (context) => _ConfirmPairingSheet(info: info),
  );
  if (confirmed != true || !context.mounted) return null;

  Future<PairingResult?> attempt({required bool saveIfUnreachable}) async {
    final progress = DialogRoute<void>(
      context: navigator.context,
      barrierDismissible: false,
      builder: (_) => const PopScope(
        canPop: false,
        child: AlertDialog(
          content: Row(
            children: [
              SizedBox(
                width: 24,
                height: 24,
                child: CircularProgressIndicator(strokeWidth: 3),
              ),
              SizedBox(width: 20),
              Expanded(child: Text('Connecting to your server…')),
            ],
          ),
        ),
      ),
    );
    unawaited(navigator.push(progress));
    try {
      return await pairServer(
        container,
        info,
        saveIfUnreachable: saveIfUnreachable,
      );
    } finally {
      if (progress.isActive) navigator.removeRoute(progress);
    }
  }

  try {
    final result = await attempt(saveIfUnreachable: false);
    if (result != null) {
      messenger
        ?..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(content: Text('Paired with ${result.server.name}')),
        );
    }
    return result?.server;
  } on ServerUnreachableException {
    if (!context.mounted) return null;
    final save = await confirm(
      context,
      title: 'Server not reachable right now',
      message:
          'Couldn\'t reach ${info.name} on any of its addresses. Make sure '
          'the computer is on and you are on the same network (or connected '
          'to Tailscale).\n\nSave it anyway and connect later?',
      confirmLabel: 'Save anyway',
    );
    if (!save || !context.mounted) return null;
    final result = await attempt(saveIfUnreachable: true);
    return result?.server;
  } on ApiException catch (e) {
    if (context.mounted) {
      await showDialog<void>(
        context: context,
        builder: (context) => AlertDialog(
          title: const Text('Pairing failed'),
          content: Text(
            e is UnauthorizedException
                ? 'The server rejected the token in this pairing link. '
                      'Generate a fresh pairing QR code on your computer and try again.'
                : e.message,
          ),
          actions: [
            FilledButton(
              onPressed: () => Navigator.pop(context),
              child: const Text('OK'),
            ),
          ],
        ),
      );
    }
    return null;
  }
}

class _ConfirmPairingSheet extends StatelessWidget {
  const _ConfirmPairingSheet({required this.info});
  final PairingInfo info;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Pair with this server?', style: theme.textTheme.titleLarge),
            const SizedBox(height: 16),
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.dns_rounded),
              title: Text(info.name),
              subtitle: Text(
                info.kind.wire == 'unknown' ? 'Server' : info.kind.label,
              ),
            ),
            Text(
              'Addresses (tried in this order)',
              style: theme.textTheme.labelLarge,
            ),
            const SizedBox(height: 8),
            for (final url in info.urls)
              Padding(
                padding: const EdgeInsets.only(bottom: 6),
                child: Row(
                  children: [
                    RouteChip(route: RouteKind.classify(url), dense: true),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        url,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall,
                      ),
                    ),
                  ],
                ),
              ),
            const SizedBox(height: 20),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: () => Navigator.pop(context, false),
                    child: const Text('Cancel'),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: FilledButton(
                    onPressed: () => Navigator.pop(context, true),
                    child: const Text('Pair'),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
