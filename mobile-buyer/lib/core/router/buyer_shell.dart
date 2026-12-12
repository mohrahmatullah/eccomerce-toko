import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../network/connectivity.dart';

/// Kerangka tab akar pembeli: navigasi bawah 4 tab. Identifier lama (`home_*_button`) dipertahankan.
class BuyerShell extends ConsumerWidget {
  const BuyerShell({super.key, required this.location, required this.child});

  final String location;
  final Widget child;

  static const tabs = <(String, String, IconData, IconData, String)>[
    ('/', 'Beranda', Icons.home_outlined, Icons.home, 'buyer_nav_home'),
    (
      '/orders',
      'Pesanan',
      Icons.receipt_long_outlined,
      Icons.receipt_long,
      'home_orders_button',
    ),
    (
      '/cart',
      'Keranjang',
      Icons.shopping_cart_outlined,
      Icons.shopping_cart,
      'home_cart_button',
    ),
    (
      '/profile',
      'Profil',
      Icons.person_outline,
      Icons.person,
      'home_profile_button',
    ),
  ];

  int get _index {
    final i = tabs.indexWhere((t) => t.$1 == location);
    return i < 0 ? 0 : i;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Aksi mutasi (keranjang/checkout) dinonaktifkan saat offline (NFR-09).
    final offline = isOffline(ref);
    return PopScope(
      // Tab yang dibuka lewat `go` tidak punya halaman di bawahnya: Kembali ke Beranda, bukan keluar.
      canPop: _index == 0 || context.canPop(),
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) context.go('/');
      },
      child: Scaffold(
        body: child,
        bottomNavigationBar: NavigationBar(
          selectedIndex: _index,
          onDestinationSelected: (i) => context.go(tabs[i].$1),
          destinations: [
            for (final t in tabs)
              NavigationDestination(
                enabled: !(offline && t.$1 == '/cart'),
                icon: Semantics(identifier: t.$5, child: Icon(t.$3)),
                selectedIcon: Semantics(identifier: t.$5, child: Icon(t.$4)),
                label: t.$2,
              ),
          ],
        ),
      ),
    );
  }
}
