import 'dart:async';

import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../cart/domain/cart_models.dart';

/// Status "Menunggu penjual": hitung mundur ke batas respons. Pembatalan oleh pembeli (T4) dan pelacakan
/// lanjutan milik change order-lifecycle-handover; tombol Batalkan baru aktif di sana.
class OrderStatusPage extends StatefulWidget {
  const OrderStatusPage({super.key, required this.order, this.now});
  final PlacedOrder order;
  final DateTime Function()? now;

  @override
  State<OrderStatusPage> createState() => _OrderStatusPageState();
}

class _OrderStatusPageState extends State<OrderStatusPage> {
  Timer? _tick;
  late Duration _left;

  DateTime _now() => (widget.now ?? DateTime.now)();

  Duration _remaining() {
    final d = widget.order.expiresAt.difference(_now());
    return d.isNegative ? Duration.zero : d;
  }

  @override
  void initState() {
    super.initState();
    _left = _remaining();
    _tick = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() => _left = _remaining());
    });
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  String get _clock {
    final m = _left.inMinutes.toString().padLeft(2, '0');
    final s = (_left.inSeconds % 60).toString().padLeft(2, '0');
    return '$m:$s';
  }

  @override
  Widget build(BuildContext context) {
    final expired = _left == Duration.zero;
    return Scaffold(
      appBar: AppBar(title: const Text('Pesanan')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Semantics(
          identifier: 'order_status_pending',
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                widget.order.code,
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 8),
              Text(expired ? 'Penjual belum merespons.' : 'Menunggu penjual'),
              Semantics(
                identifier: 'order_countdown',
                child: Text(
                  expired ? 'Waktu respons habis' : 'Sisa waktu $_clock',
                  style: Theme.of(context).textTheme.headlineSmall,
                ),
              ),
              const SizedBox(height: 8),
              Text('Siapkan uang pas ${rupiah(widget.order.total)}'),
              const Spacer(),
              Semantics(
                identifier: 'order_cancel_button',
                child: const OutlinedButton(
                  onPressed: null,
                  child: Text('Batalkan'),
                ),
              ),
              TextButton(
                onPressed: () => context.go('/'),
                child: const Text('Kembali ke beranda'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
