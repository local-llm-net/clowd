import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;

import '../../core/api/api_exception.dart';
import '../../core/api/llm_client.dart';
import '../../core/providers.dart';
import '../servers/servers_controller.dart';
import 'chat_models.dart';
import 'context_window.dart';
import 'conversations_controller.dart';

/// Transient per-conversation state (the persisted part lives in
/// [conversationsProvider]).
class ChatSessionState {
  const ChatSessionState({this.streaming = false});
  final bool streaming;
}

final chatControllerProvider =
    NotifierProvider.family<ChatController, ChatSessionState, String>(
      ChatController.new,
    );

/// Sends messages for one conversation and streams the reply into it.
class ChatController extends Notifier<ChatSessionState> {
  ChatController(this.conversationId);

  final String conversationId;
  Completer<void>? _abort;
  bool _stopRequested = false;

  /// Minimum interval between UI updates while streaming.
  static const _flushInterval = Duration(milliseconds: 40);

  @override
  ChatSessionState build() {
    ref.onDispose(() => _abort?.complete());
    return const ChatSessionState();
  }

  ConversationsNotifier get _conversations =>
      ref.read(conversationsProvider.notifier);

  Conversation? get _conversation => _conversations.byId(conversationId);

  Future<void> send(String text) async {
    final conversation = _conversation;
    final trimmed = text.trim();
    if (conversation == null || trimmed.isEmpty || state.streaming) return;
    final now = DateTime.now();
    final user = ChatMessage(
      id: newId(),
      role: MessageRole.user,
      content: trimmed,
      createdAt: now,
    );
    await _conversations.save(
      conversation.copyWith(
        title: conversation.messages.isEmpty ? titleFromMessage(trimmed) : null,
        messages: [...conversation.messages, user],
        updatedAt: now,
      ),
    );
    await _complete();
  }

  /// Drops the last assistant reply (if any) and asks again.
  Future<void> regenerate() async {
    final conversation = _conversation;
    if (conversation == null || state.streaming) return;
    final messages = [...conversation.messages];
    while (messages.isNotEmpty && messages.last.role == MessageRole.assistant) {
      messages.removeLast();
    }
    if (messages.isEmpty) return;
    await _conversations.save(conversation.copyWith(messages: messages));
    await _complete();
  }

  void stop() {
    if (!state.streaming) return;
    _stopRequested = true;
    final abort = _abort;
    if (abort != null && !abort.isCompleted) abort.complete();
  }

  Future<void> _complete() async {
    var conversation = _conversation;
    if (conversation == null) return;
    final history = conversation.messages;
    final assistantId = newId();
    var reply = ChatMessage(
      id: assistantId,
      role: MessageRole.assistant,
      content: '',
      createdAt: DateTime.now(),
      status: MessageStatus.streaming,
      model: conversation.model,
    );
    _stopRequested = false;
    state = const ChatSessionState(streaming: true);

    Future<void> publish({bool persist = false}) async {
      final current = _conversation;
      if (current == null) return; // deleted mid-stream
      final messages = [
        for (final m in current.messages)
          if (m.id != assistantId) m,
        reply,
      ];
      await _conversations.save(
        current.copyWith(messages: messages, updatedAt: DateTime.now()),
        persist: persist,
      );
    }

    await publish();
    final statusNotifier = ref.read(serverStatusProvider.notifier);
    final buffer = StringBuffer();
    var lastFlush = DateTime.now();
    var attempt = 0;

    while (true) {
      attempt++;
      var received = false;
      try {
        final conn = await statusNotifier.connect(
          conversation!.serverId,
          forceProbe: attempt > 1,
        );
        final model = await _resolveModel(conversation, conn);
        if (model != conversation.model) {
          conversation = conversation.copyWith(model: model);
          reply = reply.copyWith(model: model);
          final current = _conversation;
          if (current != null) {
            await _conversations.save(
              current.copyWith(model: model),
              persist: false,
            );
          }
        }
        final client = LlmClient(
          httpClient: ref.read(httpClientProvider),
          baseUrl: conn.baseUrl,
          token: conn.token,
          requestTimeout: const Duration(seconds: 60),
        );
        _abort = Completer<void>();
        if (_stopRequested) _abort!.complete();
        final stream = client.streamChat(
          model: model,
          messages: buildRequestMessages(
            systemPrompt: conversation.systemPrompt,
            history: history,
          ),
          temperature: conversation.temperature,
          abortTrigger: _abort!.future,
        );
        await for (final delta in stream) {
          if (delta.content.isEmpty) continue;
          received = true;
          buffer.write(delta.content);
          final now = DateTime.now();
          if (now.difference(lastFlush) >= _flushInterval) {
            lastFlush = now;
            reply = reply.copyWith(content: buffer.toString());
            await publish();
          }
        }
        if (_stopRequested) throw http.RequestAbortedException();
        reply = reply.copyWith(
          content: buffer.toString(),
          status: MessageStatus.done,
          clearError: true,
        );
        break;
      } on http.RequestAbortedException {
        reply = reply.copyWith(
          content: buffer.toString(),
          status: MessageStatus.stopped,
        );
        break;
      } on ApiException catch (e) {
        if (_stopRequested) {
          reply = reply.copyWith(
            content: buffer.toString(),
            status: MessageStatus.stopped,
          );
          break;
        }
        final retryable = e is ServerUnreachableException && !received;
        if (retryable && attempt == 1) {
          // The route may have changed (left home Wi-Fi, Tailscale came up):
          // re-probe and retry once.
          continue;
        }
        if (conversation != null) {
          statusNotifier.reportFailure(conversation.serverId, e);
        }
        reply = reply.copyWith(
          content: buffer.toString(),
          status: MessageStatus.error,
          error: e.message,
        );
        break;
      } catch (e, st) {
        debugPrint('chat error: $e\n$st');
        reply = reply.copyWith(
          content: buffer.toString(),
          status: _stopRequested ? MessageStatus.stopped : MessageStatus.error,
          error: 'Something went wrong: $e',
        );
        break;
      }
    }
    _abort = null;
    await publish(persist: true);
    if (ref.mounted) state = const ChatSessionState();
  }

  /// The conversation's model, else the server's last-used model, else the
  /// loaded/first model the server lists.
  Future<String> _resolveModel(
    Conversation conversation,
    ServerConnection conn,
  ) async {
    final explicit = conversation.model ?? conn.server.lastModel;
    if (explicit != null && explicit.isNotEmpty) return explicit;
    final models = await LlmClient(
      httpClient: ref.read(httpClientProvider),
      baseUrl: conn.baseUrl,
      token: conn.token,
    ).models();
    if (models.isEmpty) throw NoModelLoadedException();
    final health = ref
        .read(serverStatusProvider.notifier)
        .statusOf(conversation.serverId)
        .health;
    final preferred = health?.modelName;
    final model = preferred != null && models.contains(preferred)
        ? preferred
        : models.first;
    await ref
        .read(serversProvider.notifier)
        .rememberModel(conn.server.id, model);
    return model;
  }
}
