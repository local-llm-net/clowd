import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/ui/widgets.dart';
import '../servers/paired_server.dart';
import '../servers/servers_controller.dart';
import 'chat_controller.dart';
import 'chat_screen.dart';
import 'conversations_controller.dart';

class ConversationsScreen extends ConsumerWidget {
  const ConversationsScreen({super.key});

  Future<void> _newChat(BuildContext context, WidgetRef ref) async {
    final servers = ref.read(serversProvider).value ?? const [];
    if (servers.isEmpty) return;
    PairedServer? server = servers.first;
    if (servers.length > 1) {
      final status = ref.read(serverStatusProvider);
      // Default to the first online server; let the user choose.
      server = await showModalBottomSheet<PairedServer>(
        context: context,
        showDragHandle: true,
        builder: (context) => SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Text(
                  'Chat with…',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
              for (final s in servers)
                ListTile(
                  leading: StatusDot(
                    color: statusColor(switch (status[s.id]?.state) {
                      Reachability.online => true,
                      Reachability.offline => false,
                      _ => null,
                    }),
                  ),
                  title: Text(s.name),
                  subtitle: Text(
                    [
                      s.kind.label,
                      if (status[s.id]?.route != null)
                        status[s.id]!.route!.label,
                      if (s.lastModel != null) s.lastModel!,
                    ].join(' · '),
                  ),
                  onTap: () => Navigator.pop(context, s),
                ),
            ],
          ),
        ),
      );
    }
    if (server == null || !context.mounted) return;
    final conversation = await ref
        .read(conversationsProvider.notifier)
        .create(serverId: server.id, model: server.lastModel);
    if (!context.mounted) return;
    await Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ChatScreen(conversationId: conversation.id),
      ),
    );
    // Drop chats the user opened but never used.
    final after = ref
        .read(conversationsProvider.notifier)
        .byId(conversation.id);
    if (after != null && after.messages.isEmpty) {
      await ref.read(conversationsProvider.notifier).delete(after.id);
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final conversations = ref.watch(conversationsProvider);
    final servers = ref.watch(serversProvider).value ?? const [];
    final names = {for (final s in servers) s.id: s.name};
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            const AppLogo(size: 28),
            const SizedBox(width: 10),
            const Text('Chats'),
            const SizedBox(width: 8),
            const BetaBadge(compact: true),
          ],
        ),
      ),
      floatingActionButton: FloatingActionButton.extended(
        key: const Key('newChat'),
        heroTag: 'newChat',
        onPressed: servers.isEmpty ? null : () => _newChat(context, ref),
        icon: const Icon(Icons.edit_square),
        label: const Text('New chat'),
      ),
      body: conversations.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => EmptyState(
          icon: Icons.error_outline_rounded,
          title: 'Could not load chats',
          message: '$e',
        ),
        data: (list) {
          final visible = list.where((c) => c.messages.isNotEmpty).toList();
          if (visible.isEmpty) {
            return const EmptyState(
              icon: Icons.chat_bubble_outline_rounded,
              title: 'No chats yet',
              message: 'Start a new chat with the model on your computer.',
            );
          }
          return ListView.separated(
            padding: const EdgeInsets.fromLTRB(8, 4, 8, 96),
            itemCount: visible.length,
            separatorBuilder: (_, _) => const Divider(indent: 72),
            itemBuilder: (context, i) {
              final c = visible[i];
              final streaming = ref.watch(
                chatControllerProvider(c.id).select((s) => s.streaming),
              );
              return Dismissible(
                key: ValueKey(c.id),
                direction: DismissDirection.endToStart,
                background: Container(
                  alignment: Alignment.centerRight,
                  padding: const EdgeInsets.only(right: 24),
                  color: theme.colorScheme.errorContainer,
                  child: Icon(
                    Icons.delete_outline_rounded,
                    color: theme.colorScheme.onErrorContainer,
                  ),
                ),
                confirmDismiss: (_) => confirm(
                  context,
                  title: 'Delete this chat?',
                  message: 'It will be removed from this phone.',
                  confirmLabel: 'Delete',
                  destructive: true,
                ),
                onDismissed: (_) {
                  ref.read(chatControllerProvider(c.id).notifier).stop();
                  ref.read(conversationsProvider.notifier).delete(c.id);
                },
                child: ListTile(
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 2,
                  ),
                  leading: CircleAvatar(
                    backgroundColor: theme.colorScheme.primaryContainer,
                    child: Icon(
                      streaming
                          ? Icons.more_horiz_rounded
                          : Icons.chat_bubble_outline_rounded,
                      size: 20,
                      color: theme.colorScheme.onPrimaryContainer,
                    ),
                  ),
                  title: Text(
                    c.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(fontWeight: FontWeight.w600),
                  ),
                  subtitle: Text(
                    c.preview,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                  trailing: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.end,
                    children: [
                      Text(
                        _when(c.updatedAt),
                        style: theme.textTheme.labelSmall,
                      ),
                      const SizedBox(height: 4),
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 96),
                        child: Text(
                          names[c.serverId] ?? 'removed',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: theme.textTheme.labelSmall?.copyWith(
                            color: theme.colorScheme.secondary,
                          ),
                        ),
                      ),
                    ],
                  ),
                  onTap: () => Navigator.push(
                    context,
                    MaterialPageRoute(
                      builder: (_) => ChatScreen(conversationId: c.id),
                    ),
                  ),
                ),
              );
            },
          );
        },
      ),
    );
  }

  static String _when(DateTime t) {
    final now = DateTime.now();
    final local = t.toLocal();
    if (now.difference(local).inDays == 0 && now.day == local.day) {
      final h = local.hour.toString().padLeft(2, '0');
      final m = local.minute.toString().padLeft(2, '0');
      return '$h:$m';
    }
    const months = [
      'Jan',
      'Feb',
      'Mar',
      'Apr',
      'May',
      'Jun',
      'Jul',
      'Aug',
      'Sep',
      'Oct',
      'Nov',
      'Dec',
    ];
    return '${local.day} ${months[local.month - 1]}';
  }
}
