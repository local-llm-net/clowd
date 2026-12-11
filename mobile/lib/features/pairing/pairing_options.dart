import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../servers/paired_server.dart';
import 'discovery.dart';
import 'pair_screens.dart';
import 'pairing_flow.dart';
import 'pairing_uri.dart';

/// The three ways to pair plus the "Discovered on this network" list.
/// Calls [onPaired] after a server was saved.
class PairingOptions extends ConsumerWidget {
  const PairingOptions({super.key, required this.onPaired});

  final void Function(PairedServer server) onPaired;

  Future<void> _pair(
    BuildContext context,
    WidgetRef ref,
    Future<PairingInfo?> Function() obtain,
  ) async {
    final info = await obtain();
    if (info == null || !context.mounted) return;
    final server = await runPairingFlow(context, info);
    if (server != null) onPaired(server);
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = Theme.of(context);
    final discovered = ref.watch(discoveredServersProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  'Pair with your computer',
                  style: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  'In Clowd, open Settings → Remote access. For mullama, run '
                  '“mullama serve --lan” or “mullama remote pair”. Both show a '
                  'QR code and a pairing link.',
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: 14),
                if (qrScanSupported) ...[
                  FilledButton.icon(
                    key: const Key('scanQr'),
                    icon: const Icon(Icons.qr_code_scanner_rounded),
                    label: const Text('Scan QR code'),
                    onPressed: () => _pair(
                      context,
                      ref,
                      () => Navigator.push<PairingInfo>(
                        context,
                        MaterialPageRoute(builder: (_) => const ScanQrScreen()),
                      ),
                    ),
                  ),
                  const SizedBox(height: 10),
                ],
                (qrScanSupported ? OutlinedButton.icon : FilledButton.icon)(
                  key: const Key('pasteLink'),
                  icon: const Icon(Icons.content_paste_rounded),
                  label: const Text('Paste pairing link'),
                  onPressed: () => _pair(
                    context,
                    ref,
                    () => showDialog<PairingInfo>(
                      context: context,
                      builder: (_) => const PasteLinkDialog(),
                    ),
                  ),
                ),
                const SizedBox(height: 4),
                TextButton.icon(
                  key: const Key('enterManually'),
                  icon: const Icon(Icons.keyboard_rounded, size: 18),
                  label: const Text('Enter manually'),
                  onPressed: () => _pair(
                    context,
                    ref,
                    () => Navigator.push<PairingInfo>(
                      context,
                      MaterialPageRoute(
                        builder: (_) => const ManualEntryScreen(),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 20),
        Row(
          children: [
            Flexible(
              child: Text(
                'Discovered on this network',
                style: theme.textTheme.titleSmall?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
            const SizedBox(width: 8),
            if (discovered.isLoading ||
                (discovered.value?.isEmpty ?? true) && !discovered.hasError)
              const SizedBox(
                width: 14,
                height: 14,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
          ],
        ),
        const SizedBox(height: 8),
        ...switch (discovered.value) {
          final list? when list.isNotEmpty => [
            for (final server in list)
              Card(
                margin: const EdgeInsets.only(bottom: 8),
                child: ListTile(
                  leading: const Icon(Icons.computer_rounded),
                  title: Text(server.name),
                  subtitle: Text(
                    '${server.kind.wire == 'unknown' ? 'Server' : server.kind.label} · ${server.baseUrl}',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  trailing: const Icon(Icons.chevron_right_rounded),
                  onTap: () => _pair(
                    context,
                    ref,
                    () => Navigator.push<PairingInfo>(
                      context,
                      MaterialPageRoute(
                        builder: (_) => ManualEntryScreen(discovered: server),
                      ),
                    ),
                  ),
                ),
              ),
          ],
          _ => [
            Text(
              'Looking for Clowd and mullama servers on your Wi-Fi… '
              'Servers only appear here when remote access is turned on. '
              'You will still need the pairing code.',
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
          ],
        },
        const SizedBox(height: 16),
        const TailscaleHelp(),
      ],
    );
  }
}

class TailscaleHelp extends StatelessWidget {
  const TailscaleHelp({super.key});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final steps = [
      'Install Tailscale on your phone and on the computer running Clowd or mullama.',
      'Sign both into the same tailnet (same Tailscale account).',
      'Pair (or re-pair) while Tailscale is on: the pairing link then also '
          'includes the computer\'s Tailscale address.',
      'Away from home, Clowd Companion switches to the Tailscale route '
          'automatically. Your chats stay end-to-end encrypted by Tailscale.',
    ];
    return Card(
      child: Theme(
        data: theme.copyWith(dividerColor: Colors.transparent),
        child: ExpansionTile(
          leading: Icon(
            Icons.vpn_lock_rounded,
            color: theme.colorScheme.secondary,
          ),
          title: const Text('Away from home? Use Tailscale'),
          subtitle: const Text('Reach your computer securely from anywhere'),
          childrenPadding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
          children: [
            for (final (i, step) in steps.indexed)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    CircleAvatar(
                      radius: 11,
                      backgroundColor: theme.colorScheme.secondaryContainer,
                      child: Text(
                        '${i + 1}',
                        style: TextStyle(
                          fontSize: 12,
                          color: theme.colorScheme.onSecondaryContainer,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(child: Text(step)),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// Screen used from the Servers tab to pair an additional server.
class AddServerScreen extends StatelessWidget {
  const AddServerScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Pair a server')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [PairingOptions(onPaired: (_) => Navigator.pop(context))],
      ),
    );
  }
}
