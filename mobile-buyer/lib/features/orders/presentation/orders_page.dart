import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/widgets/ddk_layout.dart';
import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../cart/domain/cart_models.dart';
import '../data/orders_api.dart';
import '../domain/order_models.dart';

/// Cache daftar terakhir (memori) untuk tampilan offline.
class OrdersCache extends Notifier<List<OrderSummary>?> {
  @override
  List<OrderSummary>? build() => null;
  void put(List<OrderSummary> rows) => state = rows;
}

final ordersCacheProvider = NotifierProvider<OrdersCache, List<OrderSummary>?>(
  OrdersCache.new,
);

class OrdersPage extends ConsumerStatefulWidget {
  const OrdersPage({super.key});

  @override
  ConsumerState<OrdersPage> createState() => _OrdersPageState();
}

class _OrdersPageState extends ConsumerState<OrdersPage> {
  var _history = false;
  var _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final rows = await ref.read(ordersApiProvider).list();
      if (!mounted) return;
      ref.read(ordersCacheProvider.notifier).put(rows);
      setState(() {
        _loading = false;
        _error = null;
      });
    } on ApiException catch (e) {
      if (mounted) {
        setState(() {
          _loading = false;
          _error = e.message;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final all = ref.watch(ordersCacheProvider);
    final rows = [
      for (final o in all ?? const <OrderSummary>[])
        if (o.isFinal == _history) o,
    ];
    final offline = isOffline(ref);
    return Scaffold(
      appBar: AppBar(title: const Text('Pesanan saya')),
      body: Column(
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Semantics(
                identifier: 'orders_tab_active',
                child: ChoiceChip(
                  label: const Text('Aktif'),
                  selected: !_history,
                  onSelected: (_) => setState(() => _history = false),
                ),
              ),
              const SizedBox(width: 8),
              Semantics(
                identifier: 'orders_tab_history',
                child: ChoiceChip(
                  label: const Text('Riwayat'),
                  selected: _history,
                  onSelected: (_) => setState(() => _history = true),
                ),
              ),
            ],
          ),
          if (offline && all != null)
            const Padding(
              padding: EdgeInsets.all(8),
              child: Text('Anda sedang offline'),
            ),
          Expanded(
            child: _loading && all == null
                ? const Center(child: CircularProgressIndicator())
                : _error != null && all == null
                ? Center(
                    child: Semantics(
                      identifier: 'orders_error',
                      child: Text(_error!),
                    ),
                  )
                : rows.isEmpty
                ? Semantics(
                    identifier: 'orders_empty',
                    container: true,
                    child: const DdkEmptyState(
                      icon: Icons.receipt_long_outlined,
                      title: 'Belum ada pesanan.',
                      message: 'Pesanan Anda akan muncul di sini.',
                    ),
                  )
                : RefreshIndicator(
                    onRefresh: _load,
                    child: ListView(
                      padding: const EdgeInsets.all(16),
                      children: [
                        for (final o in rows)
                          DdkOrderTile(
                            id: 'order_card_${o.code}',
                            code: o.code,
                            status: o.status,
                            statusText: statusLabel(o.status),
                            subtitle: o.storeName,
                            total: rupiah(o.total),
                            onTap: () async {
                              await context.push('/orders/${o.id}');
                              if (mounted) _load();
                            },
                          ),
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
