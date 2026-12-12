import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../features/disputes/presentation/dispute_detail_page.dart';
import '../../features/disputes/presentation/dispute_form_page.dart';
import '../../features/disputes/presentation/disputes_page.dart';

import 'package:material_ui/material_ui.dart';

import '../../features/auth/presentation/auth_providers.dart';
import '../../features/auth/presentation/forgot_page.dart';
import '../../features/auth/presentation/login_page.dart';
import '../../features/auth/presentation/otp_page.dart';
import '../../features/auth/presentation/register_page.dart';
import '../../features/cart/domain/cart_models.dart';
import '../../features/cart/presentation/cart_page.dart';
import '../../features/checkout/presentation/checkout_page.dart';
import '../../features/checkout/presentation/order_status_page.dart';
import '../../features/discovery/data/discovery_api.dart';
import '../../features/discovery/presentation/detail_pages.dart';
import '../../features/discovery/presentation/home_page.dart';
import '../../features/orders/presentation/handover_page.dart';
import '../../features/orders/presentation/order_detail_page.dart';
import '../../features/orders/presentation/orders_page.dart';
import '../../features/profile/presentation/help_page.dart';
import '../../features/profile/presentation/profile_page.dart';
import '../../features/reviews/presentation/review_page.dart';
import '../location/gps_gate_host.dart';
import 'buyer_shell.dart';

const _publicRoutes = {'/login', '/register', '/register/otp', '/forgot'};

/// Guard auth: tanpa sesi hanya rute publik; dengan sesi, rute publik mengarah ke beranda.
/// Gate GPS membungkus Navigator (`GpsGateHost`, change gps-integrity).
final appRouterProvider = Provider<GoRouter>((ref) {
  final refresh = ValueNotifier<int>(0);
  ref.listen(authControllerProvider, (_, _) => refresh.value++);
  ref.listen(registerDraftProvider, (_, _) => refresh.value++);
  ref.onDispose(refresh.dispose);

  final router = GoRouter(
    initialLocation: '/splash',
    refreshListenable: refresh,
    redirect: (context, state) {
      final auth = ref.read(authControllerProvider);
      final loc = state.matchedLocation;
      if (auth.status == AuthStatus.unknown) {
        return loc == '/splash' ? null : '/splash';
      }
      if (auth.status == AuthStatus.signedOut) {
        if (!_publicRoutes.contains(loc)) {
          return '/login';
        }
        if (loc == '/register/otp' && ref.read(registerDraftProvider) == null) {
          return '/register';
        }
        return null;
      }
      return (loc == '/splash' || _publicRoutes.contains(loc)) ? '/' : null;
    },
    routes: [
      // Gate lokasi di dalam Router: BackButtonListener menahan tombol kembali Android (BUY-GPS-01, M08).
      ShellRoute(
        builder: (_, _, child) => GpsGateHost(child: child),
        routes: [
          GoRoute(
            path: '/splash',
            builder: (_, _) => const Scaffold(
              body: Center(child: CircularProgressIndicator()),
            ),
          ),
          // Tab akar dengan navigasi bawah; layar detail dan checkout di luar shell.
          ShellRoute(
            builder: (_, st, child) =>
                BuyerShell(location: st.matchedLocation, child: child),
            routes: [
              GoRoute(path: '/', builder: (_, _) => const HomePage()),
              GoRoute(path: '/orders', builder: (_, _) => const OrdersPage()),
              GoRoute(path: '/cart', builder: (_, _) => const CartPage()),
              GoRoute(path: '/profile', builder: (_, _) => const ProfilePage()),
            ],
          ),
          GoRoute(
            path: '/stores/:id',
            builder: (_, st) => StoreDetailPage(
              storeId: st.pathParameters['id']!,
              spot: st.extra as Spot,
            ),
          ),
          GoRoute(
            path: '/products/:id',
            builder: (_, st) => ProductDetailPage(
              productId: st.pathParameters['id']!,
              spot: st.extra as Spot,
            ),
          ),
          GoRoute(path: '/checkout', builder: (_, _) => const CheckoutPage()),
          GoRoute(
            path: '/orders/pending',
            builder: (_, st) => OrderStatusPage(order: st.extra as PlacedOrder),
          ),
          GoRoute(
            path: '/orders/:id',
            builder: (_, st) =>
                OrderDetailPage(orderId: st.pathParameters['id']!),
          ),
          GoRoute(
            path: '/orders/:id/pin',
            builder: (_, st) => HandoverPage(orderId: st.pathParameters['id']!),
          ),
          GoRoute(
            path: '/orders/:id/dispute',
            builder: (_, st) =>
                DisputeFormPage(orderId: st.pathParameters['id']!),
          ),
          GoRoute(
            path: '/orders/:id/review',
            builder: (_, st) => ReviewPage(orderId: st.pathParameters['id']!),
          ),
          GoRoute(path: '/help', builder: (_, _) => const HelpPage()),
          GoRoute(path: '/disputes', builder: (_, _) => const DisputesPage()),
          GoRoute(
            path: '/disputes/:id',
            builder: (_, st) =>
                DisputeDetailPage(disputeId: st.pathParameters['id']!),
          ),
          GoRoute(path: '/login', builder: (_, _) => const LoginPage()),
          GoRoute(path: '/register', builder: (_, _) => const RegisterPage()),
          GoRoute(
            path: '/register/otp',
            builder: (_, _) => const RegisterOtpPage(),
          ),
          GoRoute(path: '/forgot', builder: (_, _) => const ForgotPage()),
        ],
      ),
    ],
  );
  ref.onDispose(router.dispose);
  return router;
});
