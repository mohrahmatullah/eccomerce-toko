import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../auth/presentation/auth_providers.dart';
import '../../dashboard/data/dashboard_api.dart';
import '../../dashboard/domain/dashboard_models.dart';
import '../../onboarding/data/store_api.dart';
import '../../orders/data/orders_api.dart';
import '../../orders/domain/order_models.dart';
import '../../store/presentation/heartbeat_host.dart';

/// Data ringkas Beranda; tiap sumber gagal sendiri-sendiri agar layar tetap dapat dipakai.
class HomeSummary {
  const HomeSummary({
    this.dashboard,
    this.storeName,
    this.storeOpen,
    this.pending = const [],
    this.failed = false,
  });

  final Dashboard? dashboard;
  final String? storeName;
  final bool? storeOpen;
  final List<OrderRow> pending;
  final bool failed;
}

final homeSummaryProvider = FutureProvider.autoDispose<HomeSummary>((
  ref,
) async {
  Dashboard? d;
  MyStore? store;
  var pending = <OrderRow>[];
  var failed = false;
  try {
    d = await ref.read(dashboardApiProvider).load('today');
  } on Object {
    failed = true;
  }
  try {
    store = await ref.read(storeApiProvider).myStore();
  } on Object {
    // nama toko opsional
  }
  try {
    pending = [
      for (final r in await ref.read(ordersApiProvider).list())
        if (r.status == 'PENDING_SELLER') r,
    ];
  } on Object {
    failed = true;
  }
  return HomeSummary(
    dashboard: d,
    storeName: store?.name,
    storeOpen: store?.openEffective,
    pending: pending,
    failed: failed,
  );
});

String greetingFor(DateTime now) {
  final h = now.hour;
  if (h < 11) return 'Selamat pagi';
  if (h < 15) return 'Selamat siang';
  if (h < 18) return 'Selamat sore';
  return 'Selamat malam';
}

/// Beranda penjual: sapaan, status toko, dua angka hari ini, satu aksi utama untuk pesanan baru, pintasan.
class HomePage extends ConsumerWidget {
  const HomePage({super.key, this.now});

  /// Untuk tes: jam tetap.
  final DateTime? now;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final user = ref.watch(authControllerProvider).user;
    final summary = ref.watch(homeSummaryProvider);
    final s = summary.asData?.value;
    final t = Theme.of(context).textTheme;
    final d = s?.dashboard;
    return HeartbeatHost(
      child: Scaffold(
        body: RefreshIndicator(
          onRefresh: () => ref.refresh(homeSummaryProvider.future),
          child: ListView(
            padding: EdgeInsets.zero,
            children: [
              _Header(
                greeting: greetingFor(now ?? DateTime.now()),
                name: user?.fullName ?? '',
                storeName: s?.storeName,
                storeOpen: s?.storeOpen,
                onBell: () => context.go('/notifications'),
              ),
              DdkPage(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
                  child: Transform.translate(
                    offset: const Offset(0, -28),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(
                              child: DdkStatCard(
                                id: 'home_stat_orders',
                                label: 'Pesanan hari ini',
                                value: d == null ? '-' : '${d.ordersToday}',
                              ),
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: DdkStatCard(
                                id: 'home_stat_cash',
                                label: 'Tunai masuk',
                                value: d == null ? '-' : rupiah(d.cashToday),
                              ),
                            ),
                          ],
                        ),
                        if (summary.hasError ||
                            (s?.failed ?? false) && d == null)
                          _SummaryError(
                            onRetry: () => ref.invalidate(homeSummaryProvider),
                          ),
                        if (s != null && s.pending.isNotEmpty) ...[
                          const SizedBox(height: 12),
                          _PendingCard(
                            count: s.pending.length,
                            soonest: _soonest(s.pending),
                            onTap: () => context.go('/orders'),
                          ),
                        ],
                        const SizedBox(height: 12),
                        const DdkSectionHeader('Pintasan'),
                        _Shortcuts(),
                        if (d != null && d.warnings.isNotEmpty) ...[
                          const SizedBox(height: 12),
                          for (final w in d.warnings)
                            Padding(
                              padding: const EdgeInsets.only(bottom: 8),
                              child: Row(
                                children: [
                                  const Icon(
                                    Icons.warning_amber_outlined,
                                    color: AppTokens.warning,
                                    size: 20,
                                  ),
                                  const SizedBox(width: 8),
                                  Expanded(child: Text(w, style: t.bodySmall)),
                                ],
                              ),
                            ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  static DateTime? _soonest(List<OrderRow> rows) {
    DateTime? best;
    for (final r in rows) {
      final e = r.expiresAt;
      if (e != null && (best == null || e.isBefore(best))) best = e;
    }
    return best;
  }
}

class _Header extends StatelessWidget {
  const _Header({
    required this.greeting,
    required this.name,
    required this.storeName,
    required this.storeOpen,
    required this.onBell,
  });

  final String greeting;
  final String name;
  final String? storeName;
  final bool? storeOpen;
  final VoidCallback onBell;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    const onDark = Color(0xFFFFFFFF);
    return Container(
      decoration: const BoxDecoration(
        color: AppTokens.primary,
        borderRadius: BorderRadius.vertical(bottom: Radius.circular(24)),
      ),
      padding: const EdgeInsets.only(bottom: 52),
      child: SafeArea(
        bottom: false,
        child: DdkPage(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            greeting,
                            style: t.bodySmall?.copyWith(
                              color: onDark.withValues(alpha: .85),
                            ),
                          ),
                          Semantics(
                            identifier: 'seller_home',
                            child: Text(
                              name.isEmpty ? 'Penjual' : name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.headlineSmall?.copyWith(
                                color: onDark,
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                    Semantics(
                      identifier: 'home_notifications_bell',
                      button: true,
                      label: 'Notifikasi',
                      child: ExcludeSemantics(
                        child: IconButton(
                          onPressed: onBell,
                          icon: const Icon(
                            Icons.notifications_outlined,
                            color: onDark,
                          ),
                          tooltip: 'Notifikasi',
                          style: IconButton.styleFrom(
                            backgroundColor: onDark.withValues(alpha: .14),
                            minimumSize: const Size(48, 48),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    if (storeOpen != null)
                      Semantics(
                        identifier: 'home_store_status',
                        child: storeOpen!
                            ? const DdkStatusPill.ok('Toko buka')
                            : const DdkStatusPill('Toko tutup'),
                      ),
                    if (storeName != null) ...[
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          storeName!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: t.bodyMedium?.copyWith(
                            color: onDark.withValues(alpha: .9),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _PendingCard extends StatelessWidget {
  const _PendingCard({
    required this.count,
    required this.soonest,
    required this.onTap,
  });

  final int count;
  final DateTime? soonest;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    final left = soonest?.difference(DateTime.now());
    final mins = left == null ? null : (left.inSeconds / 60).ceil();
    const onAccent = AppTokens.onAccent;
    return Semantics(
      identifier: 'home_pending_card',
      container: true,
      child: Card(
        margin: EdgeInsets.zero,
        color: AppTokens.accent,
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                '$count pesanan baru',
                style: t.titleMedium?.copyWith(
                  color: onAccent,
                  fontWeight: FontWeight.w700,
                ),
              ),
              Text(
                mins == null
                    ? 'Terima sebelum batas waktu.'
                    : mins <= 0
                    ? 'Batas waktu hampir habis.'
                    : 'Terima dalam $mins menit atau dibatalkan otomatis.',
                style: t.bodySmall?.copyWith(color: onAccent),
              ),
              const SizedBox(height: 12),
              Semantics(
                identifier: 'home_pending_open_button',
                button: true,
                child: FilledButton(
                  onPressed: onTap,
                  style: FilledButton.styleFrom(
                    backgroundColor: onAccent,
                    foregroundColor: AppTokens.accent,
                  ),
                  child: const Text('Lihat pesanan'),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SummaryError extends StatelessWidget {
  const _SummaryError({required this.onRetry});
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      identifier: 'home_summary_error',
      container: true,
      child: Padding(
        padding: const EdgeInsets.only(top: 8),
        child: Row(
          children: [
            const Icon(Icons.info_outline, color: AppTokens.info, size: 20),
            const SizedBox(width: 8),
            const Expanded(child: Text('Ringkasan belum dapat dimuat.')),
            TextButton(onPressed: onRetry, child: const Text('Coba lagi')),
          ],
        ),
      ),
    );
  }
}

class _Shortcuts extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    final items = <(String, IconData, String, String, String)>[
      (
        'seller_open_orders_button',
        Icons.receipt_long_outlined,
        'Pesanan',
        'Terima dan antar',
        '/orders',
      ),
      (
        'seller_open_products_button',
        Icons.inventory_2_outlined,
        'Produk saya',
        'Stok dan harga',
        '/products',
      ),
      (
        'seller_open_store_button',
        Icons.storefront_outlined,
        'Toko saya',
        'Radius, jam, lokasi',
        '/store',
      ),
      (
        'seller_open_dashboard_button',
        Icons.bar_chart_outlined,
        'Dashboard',
        'Ringkasan periode',
        '/dashboard',
      ),
      (
        'seller_open_notifications_button',
        Icons.notifications_outlined,
        'Notifikasi',
        'Kabar terbaru',
        '/notifications',
      ),
      (
        'seller_open_disputes_button',
        Icons.gavel_outlined,
        'Sengketa',
        'Retur dan klaim',
        '/disputes',
      ),
      (
        'seller_open_strikes_button',
        Icons.flag_outlined,
        'Strike',
        'Pelanggaran aktif',
        '/strikes',
      ),
    ];
    return LayoutBuilder(
      builder: (context, c) {
        final w = (c.maxWidth - 12) / 2;
        return Wrap(
          spacing: 12,
          runSpacing: 12,
          children: [
            for (final i in items)
              SizedBox(
                width: w,
                child: DdkActionTile(
                  id: i.$1,
                  icon: i.$2,
                  label: i.$3,
                  subtitle: i.$4,
                  onTap: () => context.go(i.$5),
                ),
              ),
          ],
        );
      },
    );
  }
}

/// Dipakai tab Akun; ditaruh di sini agar tombol debug tetap satu tempat.
bool get showDebugTools => kDebugMode;
