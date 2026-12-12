import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Kerangka tab akar penjual: navigasi bawah 5 tab. Subhalaman berada di luar shell.
class SellerShell extends StatelessWidget {
  const SellerShell({super.key, required this.location, required this.child});

  final String location;
  final Widget child;

  static const tabs = <(String, String, IconData, IconData, String)>[
    ('/', 'Beranda', Icons.home_outlined, Icons.home, 'seller_nav_home'),
    (
      '/orders',
      'Pesanan',
      Icons.receipt_long_outlined,
      Icons.receipt_long,
      'seller_nav_orders',
    ),
    (
      '/products',
      'Produk',
      Icons.inventory_2_outlined,
      Icons.inventory_2,
      'seller_nav_products',
    ),
    (
      '/store',
      'Toko',
      Icons.storefront_outlined,
      Icons.storefront,
      'seller_nav_store',
    ),
    (
      '/account',
      'Akun',
      Icons.person_outline,
      Icons.person,
      'seller_nav_account',
    ),
  ];

  int get _index {
    final i = tabs.indexWhere((t) => t.$1 == location);
    return i < 0 ? 0 : i;
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: _index == 0,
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
