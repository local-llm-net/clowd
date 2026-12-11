import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path_provider/path_provider.dart';

import 'app.dart';
import 'core/providers.dart';
import 'core/storage/json_store.dart';
import 'core/storage/token_store.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final dir = await getApplicationSupportDirectory();
  final TokenStore tokens = Platform.isLinux
      ? FallbackTokenStore(
          primary: SecureTokenStore(),
          fallbackFile: File('${dir.path}/tokens.json'),
        )
      : SecureTokenStore();

  // Desktop-only testing aid: CLOWD_THEME=dark|light forces a theme.
  final forced = Platform.environment['CLOWD_THEME'];
  final themeMode = switch (forced) {
    'dark' => ThemeMode.dark,
    'light' => ThemeMode.light,
    _ => ThemeMode.system,
  };

  runApp(
    ProviderScope(
      // Errors are shown to the user with a retry action; don't silently
      // retry network calls in the background.
      retry: (_, _) => null,
      overrides: [
        jsonStoreProvider.overrideWithValue(FileJsonStore(dir)),
        tokenStoreProvider.overrideWithValue(tokens),
      ],
      child: ClowdCompanionApp(themeMode: themeMode),
    ),
  );
}
