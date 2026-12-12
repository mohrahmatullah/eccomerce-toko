import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../features/disputes/presentation/dispute_detail_page.dart';
import '../../features/disputes/presentation/disputes_page.dart';
import '../../features/strikes/presentation/strikes_page.dart';
import '../../features/dashboard/presentation/dashboard_page.dart';
import '../../features/landing/presentation/landing_page.dart';
import '../../features/notifications/presentation/notifications_page.dart';

import 'package:material_ui/material_ui.dart';

import '../../features/orders/presentation/handover_page.dart';
import '../../features/orders/presentation/order_detail_page.dart';
import '../../features/orders/presentation/orders_page.dart';
import '../../features/products/presentation/product_form_page.dart';
import '../../features/products/presentation/products_page.dart';
import '../../features/auth/presentation/auth_providers.dart';
import '../../features/auth/presentation/forgot_page.dart';
import '../../features/auth/presentation/login_page.dart';
import '../../features/auth/presentation/register_otp_page.dart';
import '../../features/auth/presentation/register_page.dart';
import '../../features/auth/presentation/sessions_page.dart';
import '../../features/debug/seller_gps_probe.dart';
import '../../features/home/presentation/account_page.dart';
import '../../features/home/presentation/home_page.dart';
import '../../features/onboarding/presentation/onboarding_page.dart';
import '../../features/store/presentation/store_page.dart';
import 'seller_shell.dart';

const _publicRoutes = {
  '/landing',
  '/login',
  '/register',
  '/register/otp',
  '/forgot',
};

/// Guard auth: tanpa sesi hanya rute publik; dengan sesi, rute publik mengarah ke beranda.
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
        if (loc == '/register/otp' && ref.read(registerDraftProvider) == null) {
          return '/register';
        }
        return _publicRoutes.contains(loc) ? null : '/landing';
      }
      return (loc == '/splash' || _publicRoutes.contains(loc)) ? '/' : null;
    },
    routes: [
      GoRoute(
        path: '/splash',
        builder: (_, _) =>
            const Scaffold(body: Center(child: CircularProgressIndicator())),
      ),
      // Tab akar dengan navigasi bawah; subhalaman (detail, form) di luar shell.
      ShellRoute(
        builder: (_, st, child) =>
            SellerShell(location: st.matchedLocation, child: child),
        routes: [
          GoRoute(path: '/', builder: (_, _) => const HomePage()),
          GoRoute(path: '/orders', builder: (_, _) => const OrdersPage()),
          GoRoute(path: '/products', builder: (_, _) => const ProductsPage()),
          GoRoute(path: '/store', builder: (_, _) => const StorePage()),
          GoRoute(path: '/account', builder: (_, _) => const AccountPage()),
        ],
      ),
      if (kDebugMode)
        GoRoute(
          path: '/debug/gps-probe',
          builder: (_, _) => const SellerGpsProbe(),
        ),
      GoRoute(path: '/landing', builder: (_, _) => const LandingPage()),
      GoRoute(path: '/login', builder: (_, _) => const LoginPage()),
      GoRoute(path: '/register', builder: (_, _) => const RegisterPage()),
      GoRoute(
        path: '/register/otp',
        builder: (_, _) => const RegisterOtpPage(),
      ),
      GoRoute(path: '/forgot', builder: (_, _) => const ForgotPage()),
      GoRoute(path: '/sessions', builder: (_, _) => const SessionsPage()),
      GoRoute(path: '/onboarding', builder: (_, _) => const OnboardingPage()),
      GoRoute(
        path: '/orders/:id',
        builder: (_, st) => OrderDetailPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(
        path: '/orders/:id/handover',
        builder: (_, st) => HandoverPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(path: '/dashboard', builder: (_, _) => const DashboardPage()),
      GoRoute(
        path: '/notifications',
        builder: (_, _) => const NotificationsPage(),
      ),
      GoRoute(path: '/strikes', builder: (_, _) => const StrikesPage()),
      GoRoute(path: '/disputes', builder: (_, _) => const DisputesPage()),
      GoRoute(
        path: '/disputes/:id',
        builder: (_, st) =>
            DisputeDetailPage(disputeId: st.pathParameters['id']!),
      ),
      GoRoute(
        path: '/products/new',
        builder: (_, _) => const ProductFormPage(),
      ),
    ],
  );
  ref.onDispose(router.dispose);
  return router;
});
