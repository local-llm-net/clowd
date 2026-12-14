import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/api/api_exception.dart';
import '../../core/ui/widgets.dart';
import '../servers/servers_controller.dart';
import 'chat_controller.dart';
import 'chat_models.dart';
import 'conversations_controller.dart';
import 'widgets/message_tile.dart';

class ChatScreen extends ConsumerStatefulWidget {
  const ChatScreen({super.key, required this.conversationId});
  final String conversationId;

  @override
  ConsumerState<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends ConsumerState<ChatScreen> {
  final _input = TextEditingController();
  final _focus = FocusNode();

  @override
  void dispose() {
    _input.dispose();
    _focus.dispose();
    super.dispose();
  }

  ChatController get _chat =>
      ref.read(chatControllerProvider(widget.conversationId).notifier);

  void _send() {
    final text = _input.text;
    if (text.trim().isEmpty) return;
    _input.clear();
    _chat.send(text);
  }

  Future<void> _menu(String action, Conversation conversation) async {
    final conversations = ref.read(conversationsProvider.notifier);
    switch (action) {
      case 'rename':
        final title = await promptText(
          context,
          title: 'Rename chat',
          initial: conversation.title,
        );
        if (title != null && title.trim().isNotEmpty) {
          await conversations.save(conversation.copyWith(title: title.trim()));
        }
      case 'delete':
        final ok = await confirm(
          context,
          title: 'Delete this chat?',
          message: 'It will be removed from this phone.',
          confirmLabel: 'Delete',
          destructive: true,
        );
        if (ok && mounted) {
          _chat.stop();
          Navigator.pop(context);
          await conversations.delete(conversation.id);
        }
    }
  }

  @override
  Widget build(BuildContext context) {
    final conversation = ref.watch(conversationProvider(widget.conversationId));
    if (conversation == null) {
      return Scaffold(
        appBar: AppBar(),
        body: const EmptyState(
          icon: Icons.chat_bubble_outline_rounded,
          title: 'This chat no longer exists',
        ),
      );
    }
    final session = ref.watch(chatControllerProvider(widget.conversationId));
    final server = ref.watch(
      serversProvider.select(
        (s) => (s.value ?? const [])
            .where((x) => x.id == conversation.serverId)
            .firstOrNull,
      ),
    );
    final status = ref.watch(
      serverStatusProvider.select(
        (s) => s[conversation.serverId] ?? const ServerStatus(),
      ),
    );
    final theme = Theme.of(context);
    final messages = conversation.messages;
    final lastAssistantIndex = messages.lastIndexWhere(
      (m) => m.role == MessageRole.assistant,
    );

    return Scaffold(
      appBar: AppBar(
        titleSpacing: 0,
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              conversation.title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.titleMedium?.copyWith(
                fontWeight: FontWeight.w700,
              ),
            ),
            const SizedBox(height: 2),
            Row(
              children: [
                StatusDot(
                  size: 7,
                  color: statusColor(switch (status.state) {
                    Reachability.online => true,
                    Reachability.offline => false,
                    _ => null,
                  }, probing: status.state == Reachability.probing),
                ),
                const SizedBox(width: 6),
                Flexible(
                  child: Text(
                    [
                      server?.name ?? 'Removed server',
                      if (status.route != null) status.route!.label,
                    ].join(' · '),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
              ],
            ),
          ],
        ),
        actions: [
          IconButton(
            key: const Key('chatSettings'),
            tooltip: 'Chat settings',
            icon: const Icon(Icons.tune_rounded),
            onPressed: () => showModalBottomSheet<void>(
              context: context,
              isScrollControlled: true,
              showDragHandle: true,
              builder: (_) =>
                  ConversationSettingsSheet(conversationId: conversation.id),
            ),
          ),
          PopupMenuButton<String>(
            onSelected: (a) => _menu(a, conversation),
            itemBuilder: (_) => const [
              PopupMenuItem(value: 'rename', child: Text('Rename')),
              PopupMenuItem(value: 'delete', child: Text('Delete chat')),
            ],
          ),
        ],
      ),
      body: Column(
        children: [
          _ModelBar(conversation: conversation, enabled: !session.streaming),
          if (server != null && status.state == Reachability.offline)
            _OfflineBanner(
              message:
                  status.error ?? const ServerUnreachableException().message,
              onRetry: () =>
                  ref.read(serverStatusProvider.notifier).probe(server.id),
            ),
          Expanded(
            child: messages.isEmpty
                ? EmptyState(
                    icon: Icons.forum_outlined,
                    title: 'Ask anything',
                    message: server == null
                        ? 'The server for this chat was removed.'
                        : 'Your message goes straight to ${server.name}.',
                  )
                : ListView.builder(
                    key: const Key('messageList'),
                    reverse: true,
                    padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
                    itemCount: messages.length,
                    itemBuilder: (context, i) {
                      final index = messages.length - 1 - i;
                      final message = messages[index];
                      return MessageTile(
                        key: ValueKey(message.id),
                        message: message,
                        isLast:
                            index == lastAssistantIndex &&
                            index == messages.length - 1,
                        onRegenerate: session.streaming
                            ? null
                            : _chat.regenerate,
                      );
                    },
                  ),
          ),
          _Composer(
            controller: _input,
            focusNode: _focus,
            streaming: session.streaming,
            enabled: server != null,
            onSend: _send,
            onStop: _chat.stop,
          ),
        ],
      ),
    );
  }
}

class _ModelBar extends ConsumerWidget {
  const _ModelBar({required this.conversation, required this.enabled});
  final Conversation conversation;
  final bool enabled;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final server = ref
        .read(serversProvider.notifier)
        .byId(conversation.serverId);
    final model = conversation.model ?? server?.lastModel;
    final scheme = Theme.of(context).colorScheme;
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: scheme.outlineVariant)),
      ),
      child: Row(
        children: [
          ActionChip(
            key: const Key('modelPicker'),
            avatar: Icon(Icons.memory_rounded, size: 16, color: scheme.primary),
            label: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 220),
              child: Text(
                model ?? 'Choose model',
                overflow: TextOverflow.ellipsis,
              ),
            ),
            onPressed: !enabled || server == null
                ? null
                : () => showModalBottomSheet<void>(
                    context: context,
                    showDragHandle: true,
                    builder: (_) => ModelPickerSheet(
                      serverId: server.id,
                      selected: model,
                      onSelected: (m) async {
                        await ref
                            .read(conversationsProvider.notifier)
                            .save(conversation.copyWith(model: m));
                        await ref
                            .read(serversProvider.notifier)
                            .rememberModel(server.id, m);
                      },
                    ),
                  ),
          ),
          const Spacer(),
          Text(
            'temp ${conversation.temperature.toStringAsFixed(1)}',
            style: Theme.of(context).textTheme.labelSmall
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

class ModelPickerSheet extends ConsumerWidget {
  const ModelPickerSheet({
    super.key,
    required this.serverId,
    required this.selected,
    required this.onSelected,
  });

  final String serverId;
  final String? selected;
  final ValueChanged<String> onSelected;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final models = ref.watch(serverModelsProvider(serverId));
    final theme = Theme.of(context);
    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(context).height * 0.6,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 8, 8),
              child: Row(
                children: [
                  Expanded(
                    child: Text('Model', style: theme.textTheme.titleLarge),
                  ),
                  IconButton(
                    tooltip: 'Refresh',
                    icon: const Icon(Icons.refresh_rounded),
                    onPressed: () =>
                        ref.invalidate(serverModelsProvider(serverId)),
                  ),
                ],
              ),
            ),
            Flexible(
              child: models.when(
                loading: () => const Padding(
                  padding: EdgeInsets.all(32),
                  child: Center(child: CircularProgressIndicator()),
                ),
                error: (e, _) => Padding(
                  padding: const EdgeInsets.all(20),
                  child: Text(
                    e is ApiException ? e.message : 'Could not load models: $e',
                    style: TextStyle(color: theme.colorScheme.error),
                  ),
                ),
                data: (list) => list.isEmpty
                    ? const Padding(
                        padding: EdgeInsets.all(20),
                        child: Text('The server lists no models.'),
                      )
                    : ListView(
                        shrinkWrap: true,
                        children: [
                          for (final m in list)
                            ListTile(
                              title: Text(m),
                              leading: Icon(
                                m == selected
                                    ? Icons.radio_button_checked_rounded
                                    : Icons.radio_button_off_rounded,
                                color: m == selected
                                    ? theme.colorScheme.primary
                                    : null,
                              ),
                              onTap: () {
                                onSelected(m);
                                Navigator.pop(context);
                              },
                            ),
                        ],
                      ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class ConversationSettingsSheet extends ConsumerStatefulWidget {
  const ConversationSettingsSheet({super.key, required this.conversationId});
  final String conversationId;

  @override
  ConsumerState<ConversationSettingsSheet> createState() =>
      _ConversationSettingsSheetState();
}

class _ConversationSettingsSheetState
    extends ConsumerState<ConversationSettingsSheet> {
  late final Conversation _initial = ref
      .read(conversationsProvider.notifier)
      .byId(widget.conversationId)!;
  late final _system = TextEditingController(text: _initial.systemPrompt);
  late double _temperature = _initial.temperature;

  @override
  void dispose() {
    _system.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final current = ref
        .read(conversationsProvider.notifier)
        .byId(widget.conversationId);
    if (current != null) {
      await ref
          .read(conversationsProvider.notifier)
          .save(
            current.copyWith(
              systemPrompt: _system.text.trim(),
              temperature: _temperature,
            ),
          );
    }
    if (mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        20,
        0,
        20,
        20 + MediaQuery.viewInsetsOf(context).bottom,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text('Chat settings', style: theme.textTheme.titleLarge),
          const SizedBox(height: 16),
          TextField(
            key: const Key('systemPrompt'),
            controller: _system,
            minLines: 2,
            maxLines: 6,
            decoration: const InputDecoration(
              labelText: 'System prompt',
              hintText: 'e.g. You are a concise assistant.',
              alignLabelWithHint: true,
            ),
          ),
          const SizedBox(height: 16),
          Row(
            children: [
              Text('Temperature', style: theme.textTheme.titleSmall),
              const Spacer(),
              Text(_temperature.toStringAsFixed(1)),
            ],
          ),
          Slider(
            value: _temperature,
            min: 0,
            max: 2,
            divisions: 20,
            label: _temperature.toStringAsFixed(1),
            onChanged: (v) => setState(() => _temperature = v),
          ),
          Text(
            'Lower is more focused, higher is more creative. Default 0.7.',
            style: theme.textTheme.bodySmall?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 16),
          Row(
            children: [
              TextButton(
                onPressed: () => setState(() {
                  _system.clear();
                  _temperature = kDefaultTemperature;
                }),
                child: const Text('Reset'),
              ),
              const Spacer(),
              FilledButton(onPressed: _save, child: const Text('Save')),
            ],
          ),
        ],
      ),
    );
  }
}

class _OfflineBanner extends StatelessWidget {
  const _OfflineBanner({required this.message, required this.onRetry});
  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      key: const Key('offlineBanner'),
      width: double.infinity,
      color: scheme.errorContainer.withValues(alpha: 0.45),
      padding: const EdgeInsets.fromLTRB(16, 8, 8, 8),
      child: Row(
        children: [
          Icon(Icons.cloud_off_rounded, size: 18, color: scheme.error),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              message,
              style: TextStyle(fontSize: 13, color: scheme.onErrorContainer),
            ),
          ),
          TextButton(onPressed: onRetry, child: const Text('Retry')),
        ],
      ),
    );
  }
}

class _Composer extends StatelessWidget {
  const _Composer({
    required this.controller,
    required this.focusNode,
    required this.streaming,
    required this.enabled,
    required this.onSend,
    required this.onStop,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final bool streaming;
  final bool enabled;
  final VoidCallback onSend;
  final VoidCallback onStop;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return SafeArea(
      top: false,
      child: Container(
        padding: const EdgeInsets.fromLTRB(12, 8, 8, 10),
        decoration: BoxDecoration(
          color: scheme.surface,
          border: Border(top: BorderSide(color: scheme.outlineVariant)),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: TextField(
                key: const Key('composer'),
                controller: controller,
                focusNode: focusNode,
                enabled: enabled,
                minLines: 1,
                maxLines: 6,
                textCapitalization: TextCapitalization.sentences,
                textInputAction: TextInputAction.newline,
                decoration: const InputDecoration(
                  hintText: 'Message',
                  isDense: true,
                ),
              ),
            ),
            const SizedBox(width: 8),
            streaming
                ? IconButton.filledTonal(
                    key: const Key('stopButton'),
                    tooltip: 'Stop',
                    onPressed: onStop,
                    icon: const Icon(Icons.stop_rounded),
                  )
                : ValueListenableBuilder(
                    valueListenable: controller,
                    builder: (context, value, _) => IconButton.filled(
                      key: const Key('sendButton'),
                      tooltip: 'Send',
                      onPressed: enabled && value.text.trim().isNotEmpty
                          ? onSend
                          : null,
                      icon: const Icon(Icons.arrow_upward_rounded),
                    ),
                  ),
          ],
        ),
      ),
    );
  }
}
