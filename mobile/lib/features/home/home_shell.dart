import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/ui/widgets.dart';
import '../chat/conversations_screen.dart';
import '../onboarding/onboarding_screen.dart';
import '../servers/servers_controller.dart';
import '../servers/servers_screen.dart';
import '../settings/settings_screen.dart';

/// Root: onboarding until a server is paired, then Chats / Servers /
/// Settings tabs.
class HomeShell extends ConsumerStatefulWidget {
  const HomeShell({super.key});

  @override
  ConsumerState<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends ConsumerState<HomeShell> {
  int _tab = 0;
  late final AppLifecycleListener _lifecycle;

  @override
  void initState() {
    super.initState();
    // Coming back to the app is a good moment to re-check routes: the phone
    // may have switched networks while we were in the background.
    _lifecycle = AppLifecycleListener(
      onResume: () =>
          unawaited(ref.read(serverStatusProvider.notifier).probeAll()),
    );
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // Keep the status notifier alive (it listens for network changes).
    ref.watch(serverStatusProvider);
    final servers = ref.watch(serversProvider);
    return servers.when(
      loading: () => const Scaffold(body: Center(child: AppLogo(size: 96))),
      error: (e, _) => Scaffold(
        body: EmptyState(
          icon: Icons.error_outline_rounded,
          title: 'Could not load your servers',
          message: '$e',
        ),
      ),
      data: (list) {
        if (list.isEmpty) return const OnboardingScreen();
        return Scaffold(
          body: IndexedStack(
            index: _tab,
            children: const [
              ConversationsScreen(),
              ServersScreen(),
              SettingsScreen(),
            ],
          ),
          bottomNavigationBar: NavigationBar(
            selectedIndex: _tab,
            onDestinationSelected: (i) => setState(() => _tab = i),
            destinations: const [
              NavigationDestination(
                icon: Icon(Icons.chat_bubble_outline_rounded),
                selectedIcon: Icon(Icons.chat_bubble_rounded),
                label: 'Chats',
              ),
              NavigationDestination(
                icon: Icon(Icons.dns_outlined),
                selectedIcon: Icon(Icons.dns_rounded),
                label: 'Servers',
              ),
              NavigationDestination(
                icon: Icon(Icons.settings_outlined),
                selectedIcon: Icon(Icons.settings_rounded),
                label: 'Settings',
              ),
            ],
          ),
        );
      },
    );
  }
}
