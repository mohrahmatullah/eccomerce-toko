import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/widgets/ddk_layout.dart';
import '../../../core/network/error_mapper.dart';
import '../data/orders_api.dart';
import '../domain/order_models.dart';

/// Bunyi alarm pesanan baru; tes mengganti dengan perekam.
abstract class AlarmPlayer {
  Future<void> ring();
}

class SystemAlarmPlayer implements AlarmPlayer {
  @override
  Future<void> ring() async {
    await SystemSound.play(SystemSoundType.alert);
    await HapticFeedback.vibrate();
  }
}

final alarmPlayerProvider = Provider<AlarmPlayer>((_) => SystemAlarmPlayer());

/// Kotak masuk: pesanan menunggu respons di atas. Alarm berbunyi berulang selama ada pesanan
/// `PENDING_SELLER`, dan berhenti setelah diterima atau ditolak (polling berkala; push membuka layar yang sama).
class OrdersPage extends ConsumerStatefulWidget {
  const OrdersPage({
    super.key,
    this.pollEvery = const Duration(seconds: 10),
    this.ringEvery = const Duration(seconds: 4),
  });
  final Duration pollEvery;
  final Duration ringEvery;

  @override
  ConsumerState<OrdersPage> createState() => _OrdersPageState();
}

class _OrdersPageState extends ConsumerState<OrdersPage> {
  var _rows = const <OrderRow>[];
  var _loading = true;
  String? _error;
  Timer? _poll;
  Timer? _ring;

  @override
  void initState() {
    super.initState();
    _load();
    _poll = Timer.periodic(widget.pollEvery, (_) => _load());
    _ring = Timer.periodic(widget.ringEvery, (_) {
      if (_rows.any((o) => o.status == 'PENDING_SELLER')) {
        ref.read(alarmPlayerProvider).ring();
      }
    });
  }

  @override
  void dispose() {
    _poll?.cancel();
    _ring?.cancel();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final rows = await ref.read(ordersApiProvider).list();
      if (!mounted) return;
      final firstNew =
          rows.any((o) => o.status == 'PENDING_SELLER') &&
          !_rows.any((o) => o.status == 'PENDING_SELLER');
      setState(() {
        _rows = rows;
        _loading = false;
        _error = null;
      });
      if (firstNew) ref.read(alarmPlayerProvider).ring();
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
    final pending = [
      for (final o in _rows)
        if (o.status == 'PENDING_SELLER') o,
    ];
    final others = [
      for (final o in _rows)
        if (o.status != 'PENDING_SELLER') o,
    ];
    return Scaffold(
      appBar: AppBar(title: const Text('Pesanan')),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : _error != null && _rows.isEmpty
          ? Center(
              child: Semantics(
                identifier: 'orders_error',
                child: Text(_error!),
              ),
            )
          : _rows.isEmpty
          ? Semantics(
              identifier: 'orders_empty',
              container: true,
              child: const DdkEmptyState(
                icon: Icons.receipt_long_outlined,
                title: 'Belum ada pesanan.',
                message: 'Pesanan baru muncul di sini dan berbunyi.',
              ),
            )
          : RefreshIndicator(
              onRefresh: _load,
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (pending.isNotEmpty)
                    Semantics(
                      identifier: 'orders_new_header',
                      child: Text(
                        'Pesanan Baru (${pending.length})',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                    ),
                  for (final o in pending)
                    _Card(o, urgent: true, onBack: _load),
                  if (others.isNotEmpty) const SizedBox(height: 12),
                  for (final o in others) _Card(o, onBack: _load),
                ],
              ),
            ),
    );
  }
}

class _Card extends StatelessWidget {
  const _Card(this.o, {this.urgent = false, required this.onBack});
  final OrderRow o;
  final bool urgent;
  final Future<void> Function() onBack;

  @override
  Widget build(BuildContext context) => DdkOrderTile(
    id: 'order_card_${o.code}',
    code: o.code,
    status: o.status,
    statusText: statusLabel(o.status),
    subtitle: '${o.itemsCount} item',
    total: rupiah(o.total),
    onTap: () async {
      await context.push('/orders/${o.id}');
      await onBack();
    },
  );
}
