import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../orders/domain/order_models.dart';
import '../data/dashboard_api.dart';
import '../domain/dashboard_models.dart';

const dashboardPeriods = {
  'today': 'Hari ini',
  '7d': '7 hari',
  '30d': '30 hari',
};

/// Dashboard penjual: metrik periode, status toko, peringatan.
class DashboardPage extends ConsumerStatefulWidget {
  const DashboardPage({super.key});

  @override
  ConsumerState<DashboardPage> createState() => _DashboardPageState();
}

class _DashboardPageState extends ConsumerState<DashboardPage> {
  Dashboard? _data;
  String? _error;
  var _period = 'today';

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final r = await ref.read(dashboardApiProvider).load(_period);
      if (mounted) {
        setState(() {
          _data = r;
          _error = null;
        });
      }
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Widget _tile(BuildContext context, String id, String label, String value) =>
      Semantics(
        identifier: id,
        container: true,
        label: '$label: $value',
        child: ExcludeSemantics(
          child: Card(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      label,
                      style: Theme.of(context).textTheme.bodyMedium
                          ?.copyWith(color: AppTokens.mutedForeground),
                    ),
                  ),
                  Text(
                    value,
                    style: Theme.of(context).textTheme.titleMedium
                        ?.copyWith(fontWeight: FontWeight.w700),
                  ),
                ],
              ),
            ),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final d = _data;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Dashboard'),
        leading: BackButton(onPressed: () => context.go('/')),
      ),
      body: _error != null && d == null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : d == null
          ? const DdkLoadingList(count: 4, height: 64)
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Semantics(
                    identifier: 'dashboard_status_banner',
                    container: true,
                    child: Align(
                      alignment: Alignment.centerLeft,
                      child: DdkStatusPill('Status toko: ${d.storeStatus}'),
                    ),
                  ),
                  for (final w in d.warnings)
                    Semantics(
                      identifier: 'dashboard_warning',
                      container: true,
                      child: Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: DdkNotice(
                          w,
                          icon: Icons.warning_amber_outlined,
                          tone: DdkTone.danger,
                        ),
                      ),
                    ),
                  const SizedBox(height: 12),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: [
                      for (final e in dashboardPeriods.entries)
                        Semantics(
                          identifier: 'dashboard_period_${e.key}',
                          child: ChoiceChip(
                            label: Text(e.value),
                            selected: _period == e.key,
                            onSelected: (_) {
                              setState(() => _period = e.key);
                              _load();
                            },
                          ),
                        ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  _tile(
                    context,
                    'dashboard_orders_today',
                    'Pesanan',
                    '${d.ordersToday}',
                  ),
                  _tile(
                    context,
                    'dashboard_cash_today',
                    'Kas masuk',
                    rupiah(d.cashToday),
                  ),
                  _tile(
                    context,
                    'dashboard_accept_rate',
                    'Tingkat terima',
                    d.acceptRate == null ? '-' : '${d.acceptRate!.round()}%',
                  ),
                  _tile(
                    context,
                    'dashboard_rating',
                    'Rating',
                    d.rating == null ? '-' : d.rating!.toStringAsFixed(1),
                  ),
                  _tile(
                    context,
                    'dashboard_strikes',
                    'Strike aktif',
                    '${d.activeStrikes}',
                  ),
                ],
              ),
            ),
    );
  }
}
