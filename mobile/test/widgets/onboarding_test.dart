import 'package:clowd_companion/app.dart';
import 'package:clowd_companion/core/storage/json_store.dart';
import 'package:clowd_companion/features/pairing/discovery.dart';
import 'package:clowd_companion/features/servers/server_kind.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../helpers.dart';

Future<void> pumpFor(WidgetTester tester, [int frames = 10]) async {
  for (var i = 0; i < frames; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

Future<MemoryJsonStore> pumpApp(
  WidgetTester tester, {
  FakeServer? server,
  List<DiscoveredServer> discovered = const [],
}) async {
  await tester.binding.setSurfaceSize(const Size(412, 892));
  addTearDown(() => tester.binding.setSurfaceSize(null));
  final store = MemoryJsonStore();
  final overrides = await testOverrides(
    server: server ?? FakeServer(),
    store: store,
    discovered: discovered,
  );
  await tester.pumpWidget(
    ProviderScope(
      retry: (_, _) => null,
      overrides: overrides,
      child: const ClowdCompanionApp(),
    ),
  );
  await pumpFor(tester);
  return store;
}

String validLink({int v = 1}) =>
    'localllm://pair?v=$v&kind=clowd&name=Studio%20PC&token=$testToken'
    '&u=${Uri.encodeComponent(testBaseUrl)}'
    '&u=${Uri.encodeComponent('https://studio.tail1234.ts.net')}';

void main() {
  testWidgets('onboarding explains the app and offers every pairing option', (
    tester,
  ) async {
    await pumpApp(
      tester,
      discovered: const [
        DiscoveredServer(
          name: 'Living-room PC',
          host: '192.168.1.42',
          port: 11435,
          kind: ServerKind.clowd,
        ),
      ],
    );

    expect(find.text('Clowd Companion'), findsOneWidget);
    expect(find.text('BETA'), findsOneWidget);
    expect(find.text('Pair with your computer'), findsOneWidget);
    expect(find.byKey(const Key('pasteLink')), findsOneWidget);
    expect(find.byKey(const Key('enterManually')), findsOneWidget);
    // No camera backend on the desktop test host.
    expect(find.byKey(const Key('scanQr')), findsNothing);

    await tester.scrollUntilVisible(find.text('Living-room PC'), 200);
    expect(find.text('Discovered on this network'), findsOneWidget);
    expect(find.text('Clowd · http://192.168.1.42:11435'), findsOneWidget);
    await tester.ensureVisible(find.byType(ExpansionTile));
    await pumpFor(tester);
    await tester.tap(find.text('Away from home? Use Tailscale'));
    await pumpFor(tester);
    expect(find.textContaining('same tailnet'), findsOneWidget);
  });

  testWidgets('a discovered server opens pairing with its URL pre-filled', (
    tester,
  ) async {
    await pumpApp(
      tester,
      discovered: const [
        DiscoveredServer(
          name: 'Living-room PC',
          host: '192.168.1.42',
          port: 11435,
          kind: ServerKind.mullama,
        ),
      ],
    );
    await tester.scrollUntilVisible(find.text('Living-room PC'), 200);
    await tester.tap(find.text('Living-room PC'));
    await pumpFor(tester);
    expect(find.text('Pair Living-room PC'), findsOneWidget);
    expect(find.text('http://192.168.1.42:11435'), findsOneWidget);
    expect(find.textContaining('never broadcast'), findsOneWidget);
  });

  testWidgets('pasting a malformed or too-new link shows a friendly error', (
    tester,
  ) async {
    await pumpApp(tester);
    await tester.tap(find.byKey(const Key('pasteLink')));
    await pumpFor(tester);

    await tester.enterText(find.byKey(const Key('pasteLinkField')), 'hello');
    await tester.tap(find.byKey(const Key('pasteLinkContinue')));
    await pumpFor(tester);
    expect(
      find.textContaining("doesn't look like a pairing link"),
      findsOneWidget,
    );

    await tester.enterText(
      find.byKey(const Key('pasteLinkField')),
      validLink(v: 2),
    );
    await tester.tap(find.byKey(const Key('pasteLinkContinue')));
    await pumpFor(tester);
    expect(find.textContaining('update the app'), findsOneWidget);
  });

  testWidgets('pasting a valid link pairs and lands on the chat list', (
    tester,
  ) async {
    final store = await pumpApp(tester);
    await tester.tap(find.byKey(const Key('pasteLink')));
    await pumpFor(tester);
    await tester.enterText(
      find.byKey(const Key('pasteLinkField')),
      validLink(),
    );
    await tester.tap(find.byKey(const Key('pasteLinkContinue')));
    await pumpFor(tester);

    // Confirmation sheet lists both routes in preference order.
    expect(find.text('Pair with this server?'), findsOneWidget);
    expect(find.text('Local network'), findsOneWidget);
    expect(find.text('Tailscale (encrypted)'), findsOneWidget);
    await tester.tap(find.text('Pair'));
    await pumpFor(tester, 30);

    expect(find.text('Chats'), findsWidgets);
    expect(find.text('No chats yet'), findsOneWidget);
    // Regression: the progress dialog must close even though the onboarding
    // screen that opened it was replaced by the home tabs.
    expect(find.text('Connecting to your server…'), findsNothing);
    expect(find.text('Paired with Studio PC'), findsOneWidget);
    expect(find.byKey(const Key('newChat')), findsOneWidget);
    expect(store.files['servers.json'], contains('Studio PC'));
    // The token is never written to the JSON store.
    expect(store.files.values.join(), isNot(contains(testToken)));

    await tester.tap(find.text('Servers'));
    await pumpFor(tester);
    expect(find.text('Studio PC'), findsOneWidget);
    expect(find.text('Online'), findsOneWidget);
    expect(find.text('Local network'), findsOneWidget);
    expect(find.text('Clowd 0.9.0-test'), findsOneWidget);
  });

  testWidgets('manual entry validates URL and token', (tester) async {
    await pumpApp(tester);
    await tester.tap(find.byKey(const Key('enterManually')));
    await pumpFor(tester);
    await tester.tap(find.byKey(const Key('manualContinue')));
    await pumpFor(tester);
    expect(find.text('Enter an http:// or https:// address'), findsOneWidget);
    expect(find.text('The token is required'), findsOneWidget);
  });
}
