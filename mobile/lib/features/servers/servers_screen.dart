import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/ui/widgets.dart';
import '../chat/conversations_controller.dart';
import '../pairing/pairing_options.dart';
import 'paired_server.dart';
import 'servers_controller.dart';

class ServersScreen extends ConsumerWidget {
  const ServersScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final servers = ref.watch(serversProvider).value ?? const [];
    return Scaffold(
      appBar: AppBar(
        title: const Text('Servers'),
        actions: [
          IconButton(
            tooltip: 'Check all',
            icon: const Icon(Icons.refresh_rounded),
            onPressed: () => ref.read(serverStatusProvider.notifier).probeAll(),
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: 'pairServer',
        onPressed: () => Navigator.push(
          context,
          MaterialPageRoute(builder: (_) => const AddServerScreen()),
        ),
        icon: const Icon(Icons.add_link_rounded),
        label: const Text('Pair server'),
      ),
      body: servers.isEmpty
          ? const EmptyState(
              icon: Icons.dns_outlined,
              title: 'No servers paired',
              message: 'Pair with Clowd or mullama on your computer.',
            )
          : RefreshIndicator(
              onRefresh: () =>
                  ref.read(serverStatusProvider.notifier).probeAll(),
              child: ListView.separated(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 96),
                itemCount: servers.length,
                separatorBuilder: (_, _) => const SizedBox(height: 12),
                itemBuilder: (context, i) => ServerCard(server: servers[i]),
              ),
            ),
    );
  }
}

class ServerCard extends ConsumerWidget {
  const ServerCard({super.key, required this.server});
  final PairedServer server;

  Future<void> _menu(BuildContext context, WidgetRef ref, String action) async {
    final servers = ref.read(serversProvider.notifier);
    switch (action) {
      case 'rename':
        final name = await promptText(
          context,
          title: 'Rename server',
          initial: server.name,
        );
        if (name != null) await servers.rename(server.id, name);
      case 'check':
        await ref.read(serverStatusProvider.notifier).probe(server.id);
      case 'repair':
        if (context.mounted) {
          await Navigator.push(
            context,
            MaterialPageRoute(builder: (_) => const AddServerScreen()),
          );
        }
      case 'remove':
        final ok = await confirm(
          context,
          title: 'Remove ${server.name}?',
          message:
              'This forgets the server and its access token on this phone. '
              'Your chat history stays on the device.',
          confirmLabel: 'Remove',
          destructive: true,
        );
        if (ok) {
          ref.read(serverStatusProvider.notifier).forget(server.id);
          await servers.remove(server.id);
        }
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final status = ref.watch(
      serverStatusProvider.select((s) => s[server.id] ?? const ServerStatus()),
    );
    final chats = ref.watch(
      conversationsProvider.select(
        (c) =>
            (c.value ?? const []).where((x) => x.serverId == server.id).length,
      ),
    );
    final online = switch (status.state) {
      Reachability.online => true,
      Reachability.offline => false,
      _ => null,
    };
    final health = status.health;
    final version = health?.version ?? server.version;
    final stateLabel = switch (status.state) {
      Reachability.online => 'Online',
      Reachability.offline => 'Offline',
      Reachability.probing => 'Connecting…',
      Reachability.unknown => 'Not checked',
    };
    return Card(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 4, 14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                StatusDot(
                  color: statusColor(
                    online,
                    probing: status.state == Reachability.probing,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    server.name,
                    style: theme.textTheme.titleMedium?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                PopupMenuButton<String>(
                  tooltip: 'Server options',
                  onSelected: (a) => _menu(context, ref, a),
                  itemBuilder: (_) => const [
                    PopupMenuItem(
                      value: 'check',
                      child: Text('Check connection'),
                    ),
                    PopupMenuItem(value: 'rename', child: Text('Rename')),
                    PopupMenuItem(value: 'repair', child: Text('Re-pair')),
                    PopupMenuItem(value: 'remove', child: Text('Remove')),
                  ],
                ),
              ],
            ),
            Padding(
              padding: const EdgeInsets.only(left: 20, right: 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Wrap(
                    spacing: 8,
                    runSpacing: 6,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      _Tag(
                        label:
                            server.kind.label +
                            (version == null ? '' : ' $version'),
                      ),
                      if (status.route != null) RouteChip(route: status.route!),
                      Text(
                        stateLabel,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  if (status.activeUrl != null)
                    _Line(icon: Icons.link_rounded, text: status.activeUrl!),
                  if (health?.modelLoaded != null)
                    _Line(
                      icon: Icons.memory_rounded,
                      text: health!.modelLoaded!
                          ? 'Model loaded${health.modelName == null ? '' : ': ${health.modelName}'}'
                          : 'No model loaded on the desktop',
                    ),
                  if (server.lastModel != null)
                    _Line(
                      icon: Icons.smart_toy_outlined,
                      text: 'Last used: ${server.lastModel}',
                    ),
                  _Line(
                    icon: Icons.chat_bubble_outline_rounded,
                    text:
                        '$chats chat${chats == 1 ? '' : 's'} · '
                        '${server.urls.length} address${server.urls.length == 1 ? '' : 'es'}',
                  ),
                  if (status.state == Reachability.offline ||
                      (status.error != null &&
                          status.state != Reachability.probing))
                    Padding(
                      padding: const EdgeInsets.only(top: 6),
                      child: Text(
                        status.error ?? '',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: scheme.error,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Tag extends StatelessWidget {
  const _Tag({required this.label});
  final String label;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHighest,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Text(
        label,
        style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
      ),
    );
  }
}

class _Line extends StatelessWidget {
  const _Line({required this.icon, required this.text});
  final IconData icon;
  final String text;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: Row(
        children: [
          Icon(icon, size: 14, color: theme.colorScheme.onSurfaceVariant),
          const SizedBox(width: 6),
          Expanded(
            child: Text(
              text,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
