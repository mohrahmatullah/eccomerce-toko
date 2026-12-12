import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../auth/presentation/auth_providers.dart';
import 'home_page.dart';

/// Tab Akun: profil singkat, sesi aktif, alat uji (debug), keluar.
class AccountPage extends ConsumerWidget {
  const AccountPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final user = ref.watch(authControllerProvider).user;
    final t = Theme.of(context).textTheme;
    Widget row(String id, IconData icon, String label, VoidCallback onTap) =>
        Semantics(
          identifier: id,
          button: true,
          label: label,
          child: ExcludeSemantics(
            child: Card(
              margin: const EdgeInsets.only(bottom: 8),
              child: ListTile(
                leading: Icon(icon, color: AppTokens.primary),
                title: Text(label),
                trailing: const Icon(Icons.chevron_right),
                onTap: onTap,
              ),
            ),
          ),
        );
    return Scaffold(
      appBar: AppBar(title: const Text('Akun')),
      body: DdkPage(
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            Card(
              margin: const EdgeInsets.only(bottom: 16),
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Row(
                  children: [
                    const CircleAvatar(
                      radius: 24,
                      backgroundColor: AppTokens.primarySoft,
                      child: Icon(
                        Icons.person_outline,
                        color: AppTokens.primary,
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Text(
                        user?.fullName ?? '',
                        style: t.titleMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            row(
              'auth_go_sessions_button',
              Icons.devices_outlined,
              'Sesi aktif',
              () => context.go('/sessions'),
            ),
            if (showDebugTools)
              row(
                'seller_gps_probe_open_button',
                Icons.my_location_outlined,
                'Uji GPS',
                () => context.go('/debug/gps-probe'),
              ),
            const SizedBox(height: 16),
            Semantics(
              identifier: 'auth_logout_button',
              button: true,
              label: 'Keluar',
              child: ExcludeSemantics(
                child: OutlinedButton.icon(
                  onPressed: () =>
                      ref.read(authControllerProvider.notifier).signOut(),
                  icon: const Icon(Icons.logout),
                  label: const Text('Keluar'),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
