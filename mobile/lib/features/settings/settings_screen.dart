import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../core/ui/widgets.dart';
import '../chat/conversations_controller.dart';

const kFeedbackUrl = 'https://github.com/local-llm-net/clowd/issues';

final packageInfoProvider = FutureProvider<PackageInfo>(
  (ref) => PackageInfo.fromPlatform(),
);

class SettingsScreen extends ConsumerWidget {
  const SettingsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = Theme.of(context);
    final info = ref.watch(packageInfoProvider).value;
    final chatCount = ref.watch(
      conversationsProvider.select((c) => c.value?.length ?? 0),
    );
    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                children: [
                  const AppLogo(size: 52),
                  const SizedBox(width: 14),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Text(
                              'Clowd Companion',
                              style: theme.textTheme.titleMedium?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                            const SizedBox(width: 8),
                            const BetaBadge(compact: true),
                          ],
                        ),
                        const SizedBox(height: 2),
                        Text(
                          info == null
                              ? 'Version …'
                              : 'Version ${info.version} (${info.buildNumber})',
                          style: theme.textTheme.bodySmall,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Icon(
                        Icons.science_outlined,
                        color: theme.colorScheme.secondary,
                      ),
                      const SizedBox(width: 8),
                      Text('This is a beta', style: theme.textTheme.titleSmall),
                    ],
                  ),
                  const SizedBox(height: 8),
                  const Text(
                    'Things may change or break between versions. Bug reports '
                    'and ideas are very welcome.',
                  ),
                  const SizedBox(height: 8),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton.icon(
                      onPressed: () => launchUrl(
                        Uri.parse(kFeedbackUrl),
                        mode: LaunchMode.externalApplication,
                      ),
                      icon: const Icon(Icons.bug_report_outlined),
                      label: const Text('Send feedback on GitHub'),
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Icon(
                        Icons.shield_outlined,
                        color: theme.colorScheme.primary,
                      ),
                      const SizedBox(width: 8),
                      Text('Privacy', style: theme.textTheme.titleSmall),
                    ],
                  ),
                  const SizedBox(height: 8),
                  const Text(
                    'Clowd Companion talks only to the servers you pair it '
                    'with: your own computer, over your local network or '
                    'Tailscale. There are no accounts, no analytics and no '
                    'third-party services. Chat history is stored only on '
                    'this phone, and access tokens are kept in the system '
                    'keychain / keystore.',
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                ListTile(
                  key: const Key('clearHistory'),
                  leading: Icon(
                    Icons.delete_sweep_outlined,
                    color: theme.colorScheme.error,
                  ),
                  title: const Text('Clear chat history'),
                  subtitle: Text(
                    '$chatCount chat${chatCount == 1 ? '' : 's'} on this device',
                  ),
                  onTap: chatCount == 0
                      ? null
                      : () async {
                          final ok = await confirm(
                            context,
                            title: 'Clear all chats?',
                            message:
                                'This deletes every conversation stored on this '
                                'phone. Paired servers are kept.',
                            confirmLabel: 'Clear',
                            destructive: true,
                          );
                          if (ok) {
                            await ref
                                .read(conversationsProvider.notifier)
                                .clearAll();
                            if (context.mounted) {
                              showSnack(context, 'Chat history cleared');
                            }
                          }
                        },
                ),
                const Divider(height: 1),
                ListTile(
                  leading: const Icon(Icons.description_outlined),
                  title: const Text('Open-source licenses'),
                  onTap: () => showLicensePage(
                    context: context,
                    applicationName: 'Clowd Companion',
                    applicationVersion: info?.version,
                    applicationIcon: const Padding(
                      padding: EdgeInsets.all(8),
                      child: AppLogo(size: 48),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
