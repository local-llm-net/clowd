import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/providers.dart';
import 'chat_models.dart';

const _dir = 'conversations';

/// All local conversations, newest first. Each conversation is one JSON file
/// under `<app support>/conversations/`.
final conversationsProvider =
    AsyncNotifierProvider<ConversationsNotifier, List<Conversation>>(
      ConversationsNotifier.new,
    );

class ConversationsNotifier extends AsyncNotifier<List<Conversation>> {
  @override
  Future<List<Conversation>> build() async {
    final store = ref.read(jsonStoreProvider);
    final conversations = <Conversation>[];
    for (final path in await store.list(_dir)) {
      final c = Conversation.fromJson(await store.read(path));
      if (c != null) conversations.add(c);
    }
    _sort(conversations);
    return conversations;
  }

  static void _sort(List<Conversation> list) =>
      list.sort((a, b) => b.updatedAt.compareTo(a.updatedAt));

  List<Conversation> get _current => state.value ?? const [];

  Conversation? byId(String id) {
    for (final c in _current) {
      if (c.id == id) return c;
    }
    return null;
  }

  Future<Conversation> create({required String serverId, String? model}) async {
    final now = DateTime.now();
    final conversation = Conversation(
      id: newId(),
      title: Conversation.untitled,
      serverId: serverId,
      model: model,
      createdAt: now,
      updatedAt: now,
    );
    await save(conversation);
    return conversation;
  }

  /// Replaces [conversation] in memory and, unless [persist] is false (used
  /// for per-token streaming updates), writes it to disk.
  Future<void> save(Conversation conversation, {bool persist = true}) async {
    final list = [
      for (final c in _current)
        if (c.id != conversation.id) c,
      conversation,
    ];
    _sort(list);
    state = AsyncData(list);
    if (persist) {
      await ref
          .read(jsonStoreProvider)
          .write('$_dir/${conversation.id}.json', conversation.toJson());
    }
  }

  Future<void> delete(String id) async {
    state = AsyncData([
      for (final c in _current)
        if (c.id != id) c,
    ]);
    await ref.read(jsonStoreProvider).delete('$_dir/$id.json');
  }

  Future<void> clearAll() async {
    state = const AsyncData([]);
    await ref.read(jsonStoreProvider).deleteDir(_dir);
  }
}

/// One conversation by id (null if deleted).
final conversationProvider = Provider.autoDispose.family<Conversation?, String>(
  (ref, id) {
    final list = ref.watch(conversationsProvider).value ?? const [];
    for (final c in list) {
      if (c.id == id) return c;
    }
    return null;
  },
);
