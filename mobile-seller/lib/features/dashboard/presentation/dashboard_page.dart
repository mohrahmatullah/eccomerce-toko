import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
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

  Widget _tile(String id, String label, String value) => Semantics(
    identifier: id,
    container: true,
    label: '$label: $value',
    child: ExcludeSemantics(
      child: Card(
        child: ListTile(title: Text(label), trailing: Text(value)),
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
          ? Center(child: Text(_error!))
          : d == null
          ? const Center(child: CircularProgressIndicator())
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                Semantics(
                  identifier: 'dashboard_status_banner',
                  child: Text('Status toko: ${d.storeStatus}'),
                ),
                for (final w in d.warnings)
                  Semantics(
                    identifier: 'dashboard_warning',
                    child: Container(
                      padding: const EdgeInsets.all(12),
                      margin: const EdgeInsets.only(top: 8),
                      decoration: BoxDecoration(
                        color: Theme.of(context).colorScheme.errorContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Text(w),
                    ),
                  ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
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
                _tile('dashboard_orders_today', 'Pesanan', '${d.ordersToday}'),
                _tile('dashboard_cash_today', 'Kas masuk', rupiah(d.cashToday)),
                _tile(
                  'dashboard_accept_rate',
                  'Tingkat terima',
                  d.acceptRate == null ? '-' : '${d.acceptRate!.round()}%',
                ),
                _tile(
                  'dashboard_rating',
                  'Rating',
                  d.rating == null ? '-' : d.rating!.toStringAsFixed(1),
                ),
                _tile(
                  'dashboard_strikes',
                  'Strike aktif',
                  '${d.activeStrikes}',
                ),
              ],
            ),
    );
  }
}
