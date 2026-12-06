import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../auth/presentation/auth_providers.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../../store/presentation/heartbeat_host.dart';

/// Placeholder beranda penjual. Isi (dasbor, pesanan) milik change lain.
class HomePage extends ConsumerWidget {
  const HomePage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final user = ref.watch(authControllerProvider).user;
    return HeartbeatHost(
      child: Scaffold(
        body: SafeArea(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const SizedBox(height: 24),
                Semantics(
                  identifier: 'seller_home',
                  child: Text(
                    'Halo, ${user?.fullName ?? ''}',
                    style: Theme.of(context).textTheme.headlineSmall,
                  ),
                ),
                const Spacer(),
                AuthLinkButton(
                  id: 'seller_open_dashboard_button',
                  label: 'Dashboard',
                  onPressed: () => context.go('/dashboard'),
                ),
                AuthLinkButton(
                  id: 'seller_open_notifications_button',
                  label: 'Notifikasi',
                  onPressed: () => context.go('/notifications'),
                ),
                AuthLinkButton(
                  id: 'seller_open_orders_button',
                  label: 'Pesanan',
                  onPressed: () => context.go('/orders'),
                ),
                AuthLinkButton(
                  id: 'seller_open_disputes_button',
                  label: 'Sengketa',
                  onPressed: () => context.go('/disputes'),
                ),
                AuthLinkButton(
                  id: 'seller_open_strikes_button',
                  label: 'Strike',
                  onPressed: () => context.go('/strikes'),
                ),
                AuthLinkButton(
                  id: 'seller_open_products_button',
                  label: 'Produk saya',
                  onPressed: () => context.go('/products'),
                ),
                AuthLinkButton(
                  id: 'seller_open_store_button',
                  label: 'Toko saya',
                  onPressed: () => context.go('/store'),
                ),
                if (kDebugMode)
                  AuthLinkButton(
                    id: 'seller_gps_probe_open_button',
                    label: 'Uji GPS',
                    onPressed: () => context.go('/debug/gps-probe'),
                  ),
                AuthLinkButton(
                  id: 'auth_go_sessions_button',
                  label: 'Sesi aktif',
                  onPressed: () => context.go('/sessions'),
                ),
                AuthLinkButton(
                  id: 'auth_logout_button',
                  label: 'Keluar',
                  onPressed: () =>
                      ref.read(authControllerProvider.notifier).signOut(),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
