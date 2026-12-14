import 'package:clowd_companion/core/storage/json_store.dart';
import 'package:clowd_companion/core/ui/theme.dart';
import 'package:clowd_companion/features/chat/chat_models.dart';
import 'package:clowd_companion/features/chat/chat_screen.dart';
import 'package:clowd_companion/features/chat/conversations_screen.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../helpers.dart';

const markdownReply = '''
Here is a **bold** idea and a list:

- first
- second

```python
print("hi")
```
''';

Conversation seeded({List<ChatMessage>? messages}) => Conversation(
  id: 'c1',
  title: 'Python hello',
  serverId: 'srv1',
  model: 'qwen2.5-0.5b',
  createdAt: DateTime(2026, 12, 1),
  updatedAt: DateTime(2026, 12, 1),
  messages:
      messages ??
      [
        ChatMessage(
          id: 'm1',
          role: MessageRole.user,
          content: 'Show me hello world in Python',
          createdAt: DateTime(2026, 12, 1),
        ),
        ChatMessage(
          id: 'm2',
          role: MessageRole.assistant,
          content: markdownReply,
          createdAt: DateTime(2026, 12, 1),
          model: 'qwen2.5-0.5b',
        ),
      ],
);

Future<void> pumpFor(WidgetTester tester, [int frames = 10]) async {
  for (var i = 0; i < frames; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

Future<void> pumpChat(
  WidgetTester tester, {
  required FakeServer server,
  Conversation? conversation,
  Widget? home,
}) async {
  await tester.binding.setSurfaceSize(const Size(412, 892));
  addTearDown(() => tester.binding.setSurfaceSize(null));
  final store = MemoryJsonStore();
  final c = conversation ?? seeded();
  await store.write('conversations/${c.id}.json', c.toJson());
  final overrides = await testOverrides(
    server: server,
    store: store,
    servers: [testServer(lastModel: 'qwen2.5-0.5b')],
  );
  await tester.pumpWidget(
    ProviderScope(
      retry: (_, _) => null,
      overrides: overrides,
      child: MaterialApp(
        theme: buildTheme(Brightness.dark),
        home: home ?? ChatScreen(conversationId: c.id),
      ),
    ),
  );
  await pumpFor(tester);
}

void main() {
  testWidgets('renders markdown, code blocks with copy, and actions', (
    tester,
  ) async {
    String? copied;
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map)['text'] as String;
        }
        return null;
      },
    );
    await pumpChat(tester, server: FakeServer());

    expect(find.text('Python hello'), findsOneWidget);
    expect(find.text('Show me hello world in Python'), findsOneWidget);
    expect(find.textContaining('bold', findRichText: true), findsWidgets);
    expect(find.textContaining('second', findRichText: true), findsWidgets);
    // Code block: language label, code and copy button.
    expect(find.text('python'), findsOneWidget);
    expect(find.text('print("hi")'), findsOneWidget);
    await tester.tap(find.text('Copy'));
    await pumpFor(tester, 2);
    expect(copied, 'print("hi")');

    expect(find.byKey(const Key('regenerate')), findsOneWidget);
    expect(find.text('qwen2.5-0.5b'), findsWidgets); // model chip + label
    expect(find.text('Studio PC · Local network'), findsOneWidget);
  });

  testWidgets('sending streams a reply from the server into the chat', (
    tester,
  ) async {
    final server = FakeServer(
      replyChunks: ['Streaming ', 'works ', '**fine**.'],
    );
    await pumpChat(
      tester,
      server: server,
      conversation: seeded(messages: []),
    );

    expect(find.text('Ask anything'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('composer')), 'Say hi');
    await pumpFor(tester, 2);
    await tester.tap(find.byKey(const Key('sendButton')));
    await pumpFor(tester, 20);
    // The fake HTTP response stream completes on the real event loop.
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 300)),
    );
    await pumpFor(tester, 5);

    expect(find.text('Say hi'), findsWidgets);
    expect(
      find.textContaining('Streaming works', findRichText: true),
      findsWidgets,
    );
    expect(find.byKey(const Key('stopButton')), findsNothing);
    expect(find.byKey(const Key('sendButton')), findsOneWidget);
    expect(server.requests.single['messages'], [
      {'role': 'user', 'content': 'Say hi'},
    ]);
  });

  testWidgets('a rejected token shows a re-pair error with retry', (
    tester,
  ) async {
    final server = FakeServer()..requireToken = 'something-else';
    await pumpChat(
      tester,
      server: server,
      conversation: seeded(messages: []),
    );
    await tester.enterText(find.byKey(const Key('composer')), 'Hello?');
    await pumpFor(tester, 2);
    await tester.tap(find.byKey(const Key('sendButton')));
    await pumpFor(tester, 20);

    expect(find.byKey(const Key('messageError')), findsOneWidget);
    expect(find.textContaining('Re-pair'), findsOneWidget);
    expect(find.byTooltip('Retry'), findsOneWidget);
  });

  testWidgets('chat settings edit system prompt and temperature', (
    tester,
  ) async {
    await pumpChat(tester, server: FakeServer());
    expect(find.text('temp 0.7'), findsOneWidget);
    await tester.tap(find.byKey(const Key('chatSettings')));
    await pumpFor(tester);
    await tester.enterText(find.byKey(const Key('systemPrompt')), 'Be terse.');
    await tester.drag(find.byType(Slider), const Offset(-400, 0));
    await tester.tap(find.text('Save'));
    await pumpFor(tester);
    expect(find.text('temp 0.0'), findsOneWidget);
  });

  testWidgets('conversation list shows title, preview and server', (
    tester,
  ) async {
    await pumpChat(
      tester,
      server: FakeServer(),
      home: const ConversationsScreen(),
    );
    expect(find.text('Python hello'), findsOneWidget);
    expect(find.text('Studio PC'), findsOneWidget);
    expect(find.textContaining('Here is a **bold** idea'), findsOneWidget);
  });
}
