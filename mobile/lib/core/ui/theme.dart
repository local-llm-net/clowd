import 'package:flutter/material.dart';

/// local-llm.net brand colours.
abstract final class Brand {
  static const indigo = Color(0xFF6366F1);
  static const indigoLight = Color(0xFF818CF8);
  static const cyan = Color(0xFF22D3EE);
  static const cyanDeep = Color(0xFF0E7490);
  static const ink = Color(0xFF0A0A0B);
  static const online = Color(0xFF34D399);
  static const warning = Color(0xFFFBBF24);
  static const offline = Color(0xFFF87171);
}

ThemeData buildTheme(Brightness brightness) {
  final dark = brightness == Brightness.dark;
  var scheme = ColorScheme.fromSeed(
    seedColor: Brand.indigo,
    brightness: brightness,
  );
  scheme = scheme.copyWith(
    primary: dark ? Brand.indigoLight : Brand.indigo,
    onPrimary: dark ? const Color(0xFF0B0B1A) : Colors.white,
    secondary: dark ? Brand.cyan : Brand.cyanDeep,
    onSecondary: dark ? const Color(0xFF042F36) : Colors.white,
    tertiary: dark ? const Color(0xFFA78BFA) : const Color(0xFF7C3AED),
  );
  if (dark) {
    scheme = scheme.copyWith(
      surface: const Color(0xFF0C0C10),
      onSurface: const Color(0xFFE4E4E7),
      onSurfaceVariant: const Color(0xFFA1A1AA),
      surfaceContainerLowest: Brand.ink,
      surfaceContainerLow: const Color(0xFF111117),
      surfaceContainer: const Color(0xFF15151C),
      surfaceContainerHigh: const Color(0xFF1B1B24),
      surfaceContainerHighest: const Color(0xFF23232E),
      outline: const Color(0xFF3F3F4A),
      outlineVariant: const Color(0xFF27272F),
      primaryContainer: const Color(0xFF26245A),
      onPrimaryContainer: const Color(0xFFE0E7FF),
      secondaryContainer: const Color(0xFF0B3B44),
      onSecondaryContainer: const Color(0xFFCFFAFE),
    );
  }
  final base = ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    brightness: brightness,
    scaffoldBackgroundColor: scheme.surface,
    visualDensity: VisualDensity.standard,
  );
  return base.copyWith(
    appBarTheme: AppBarTheme(
      backgroundColor: scheme.surface,
      surfaceTintColor: Colors.transparent,
      scrolledUnderElevation: 0.5,
      centerTitle: false,
      titleTextStyle: base.textTheme.titleLarge?.copyWith(
        fontWeight: FontWeight.w600,
        color: scheme.onSurface,
      ),
    ),
    cardTheme: CardThemeData(
      elevation: 0,
      color: scheme.surfaceContainerLow,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: scheme.outlineVariant),
      ),
      margin: EdgeInsets.zero,
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: scheme.surfaceContainerLow,
      indicatorColor: scheme.primaryContainer,
      height: 68,
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: scheme.surfaceContainerHigh,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: BorderSide.none,
      ),
      contentPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size(64, 48),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size(64, 48),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      ),
    ),
    snackBarTheme: const SnackBarThemeData(behavior: SnackBarBehavior.floating),
    dividerTheme: DividerThemeData(color: scheme.outlineVariant, space: 1),
  );
}
