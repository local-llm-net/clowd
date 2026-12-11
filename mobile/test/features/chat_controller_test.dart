import 'dart:async';

import 'package:clowd_companion/core/storage/token_store.dart';
import 'package:clowd_companion/features/chat/chat_controller.dart';
import 'package:clowd_companion/features/chat/chat_models.dart';
import 'package:clowd_companion/features/chat/conversations_controller.dart';
import 'package:clowd_companion/features/servers/servers_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../helpers.dart';

Future<(ProviderContainer, Conversation)> setUpChat(
  FakeServer server, {
  MemoryTokenStore? tokens,
  String? model = 'qwen2.5-0.5b',
}) async {
  final container = ProviderContainer(
    retry: (_, _) => null,
    overrides: await testOverrides(
      server: server,
      tokens: tokens,
      servers: [testServer()],
    ),
  );
  addTearDown(container.dispose);
  await container.read(serversProvider.future);
  await container.read(conversationsProvider.future);
  final conversation = await container
      .read(conversationsProvider.notifier)
      .create(serverId: 'srv1', model: model);
  return (container, conversation);
}

Conversation current(ProviderContainer c, String id) =>
    c.read(conversationsProvider.notifier).byId(id)!;

void main() {
  test('send streams the reply into the conversation and persists', () async {
    final server = FakeServer();
    final (c, conv) = await setUpChat(server);
    await c.read(chatControllerProvider(conv.id).notifier).send('  Hi there ');

    final after = current(c, conv.id);
    expect(after.title, 'Hi there');
    expect(after.messages.map((m) => m.role), [
      MessageRole.user,
      MessageRole.assistant,
    ]);
    expect(after.messages.last.content, 'Hello from **clowd**!');
    expect(after.messages.last.status, MessageStatus.done);
    expect(after.messages.last.model, 'qwen2.5-0.5b');
    expect(c.read(chatControllerProvider(conv.id)).streaming, isFalse);

    final sent = server.requests.single;
    expect(sent['model'], 'qwen2.5-0.5b');
    expect(sent['stream'], isTrue);
    expect(sent['temperature'], kDefaultTemperature);
    expect(sent['messages'], [
      {'role': 'user', 'content': 'Hi there'},
    ]);

    // Reload from the store: the finished reply was persisted.
    final reloaded = c.refresh(conversationsProvider.future);
    final list = await reloaded;
    expect(list.single.messages.last.content, 'Hello from **clowd**!');
  });

  test('sends the system prompt and full history on the next turn', () async {
    final server = FakeServer();
    final (c, conv) = await setUpChat(server);
    await c
        .read(conversationsProvider.notifier)
        .save(conv.copyWith(systemPrompt: 'Be terse.', temperature: 0.2));
    final chat = c.read(chatControllerProvider(conv.id).notifier);
    await chat.send('one');
    await chat.send('two');
    final sent = server.requests.last;
    expect(sent['temperature'], 0.2);
    expect((sent['messages'] as List).map((m) => m['role']), [
      'system',
      'user',
      'assistant',
      'user',
    ]);
  });

  test('picks and remembers a model when the chat has none', () async {
    final server = FakeServer();
    final (c, conv) = await setUpChat(server, model: null);
    await c.read(chatControllerProvider(conv.id).notifier).send('hi');
    // The first model the server lists.
    expect(server.requests.single['model'], 'qwen2.5-0.5b');
    expect(current(c, conv.id).model, 'qwen2.5-0.5b');
    expect(
      c.read(serversProvider.notifier).byId('srv1')!.lastModel,
      'qwen2.5-0.5b',
    );
  });

  test('rejected token becomes a re-pair error on the reply', () async {
    final server = FakeServer()..requireToken = 'other';
    final (c, conv) = await setUpChat(server);
    await c.read(chatControllerProvider(conv.id).notifier).send('hi');
    final reply = current(c, conv.id).messages.last;
    expect(reply.status, MessageStatus.error);
    expect(reply.error, contains('Re-pair'));
  });

  test('offline server: friendly error after one re-probe', () async {
    final server = FakeServer()..online = false;
    final (c, conv) = await setUpChat(server);
    await c.read(chatControllerProvider(conv.id).notifier).send('hi');
    final reply = current(c, conv.id).messages.last;
    expect(reply.status, MessageStatus.error);
    expect(reply.error, contains("Can't reach your server"));
    expect(c.read(serverStatusProvider)['srv1']?.state, Reachability.offline);
  });

  test('stop() cancels a reply in flight', () async {
    final server = FakeServer()..gate = Completer<void>();
    final (c, conv) = await setUpChat(server);
    final chat = c.read(chatControllerProvider(conv.id).notifier);
    final sending = chat.send('hi');
    await pumpUntil(() => server.requests.isNotEmpty);
    expect(c.read(chatControllerProvider(conv.id)).streaming, isTrue);
    chat.stop();
    server.gate!.complete();
    await sending;
    final reply = current(c, conv.id).messages.last;
    expect(reply.status, MessageStatus.stopped);
    expect(c.read(chatControllerProvider(conv.id)).streaming, isFalse);
  });

  test('regenerate replaces the last reply', () async {
    final server = FakeServer();
    final (c, conv) = await setUpChat(server);
    final chat = c.read(chatControllerProvider(conv.id).notifier);
    await chat.send('hi');
    server.replyChunks = ['Second', ' answer'];
    await chat.regenerate();
    final messages = current(c, conv.id).messages;
    expect(messages.length, 2);
    expect(messages.last.content, 'Second answer');
    expect(server.requests.length, 2);
    expect(server.requests.last['messages'], [
      {'role': 'user', 'content': 'hi'},
    ]);
  });
}

Future<void> pumpUntil(bool Function() condition) async {
  for (var i = 0; i < 200 && !condition(); i++) {
    await Future<void>.delayed(const Duration(milliseconds: 5));
  }
  expect(condition(), isTrue, reason: 'condition not met in time');
}
