import 'package:flutter/material.dart';

import 'core/ui/theme.dart';
import 'features/home/home_shell.dart';

class ClowdCompanionApp extends StatelessWidget {
  const ClowdCompanionApp({super.key, this.themeMode = ThemeMode.system});

  final ThemeMode themeMode;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Clowd Companion',
      debugShowCheckedModeBanner: false,
      theme: buildTheme(Brightness.light),
      darkTheme: buildTheme(Brightness.dark),
      themeMode: themeMode,
      home: const HomeShell(),
    );
  }
}
