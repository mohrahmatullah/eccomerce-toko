import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../orders/domain/order_models.dart' show rupiah;
import '../data/disputes_api.dart';
import '../domain/dispute_models.dart';

class DisputesPage extends ConsumerStatefulWidget {
  const DisputesPage({super.key});

  @override
  ConsumerState<DisputesPage> createState() => _DisputesPageState();
}

class _DisputesPageState extends ConsumerState<DisputesPage> {
  List<Dispute>? _rows;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final r = await ref.read(disputesApiProvider).list();
      if (mounted) setState(() => _rows = r);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rows = _rows;
    return Scaffold(
      appBar: AppBar(title: const Text('Sengketa')),
      body: _error != null && rows == null
          ? Center(child: Text(_error!))
          : rows == null
          ? const Center(child: CircularProgressIndicator())
          : rows.isEmpty
          ? Center(
              child: Semantics(
                identifier: 'seller_dispute_empty',
                child: const Text('Belum ada sengketa'),
              ),
            )
          : ListView(
              children: [
                for (final d in rows)
                  Semantics(
                    identifier: 'seller_dispute_item_${d.id}',
                    child: ListTile(
                      title: Text(d.orderCode),
                      subtitle: Text(
                        '${reasonLabels[d.reason] ?? d.reason} · ${rupiah(d.requestedAmount)}\n${statusLabel(d.status)}',
                      ),
                      isThreeLine: true,
                      onTap: () => context.push('/disputes/${d.id}'),
                    ),
                  ),
              ],
            ),
    );
  }
}
