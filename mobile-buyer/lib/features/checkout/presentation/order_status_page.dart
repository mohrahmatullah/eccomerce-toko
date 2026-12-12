import 'dart:async';

import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/widgets/ddk_layout.dart';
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
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: const Text('Pesanan')),
      body: DdkViewport(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Semantics(
            identifier: 'order_status_pending',
            child: ListView(
              children: [
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          widget.order.code,
                          style: t.titleLarge?.copyWith(
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                        const SizedBox(height: 8),
                        expired
                            ? const DdkStatusPill.warning(
                                'Penjual belum merespons.',
                              )
                            : const DdkStatusPill.warning('Menunggu penjual'),
                        const SizedBox(height: 16),
                        Semantics(
                          identifier: 'order_countdown',
                          child: Text(
                            expired
                                ? 'Waktu respons habis'
                                : 'Sisa waktu $_clock',
                            style: t.headlineSmall?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(height: 12),
                DdkNotice(
                  'Siapkan uang pas ${rupiah(widget.order.total)}',
                  icon: Icons.payments_outlined,
                ),
                const SizedBox(height: 24),
                Semantics(
                  identifier: 'order_cancel_button',
                  child: const OutlinedButton(
                    onPressed: null,
                    child: Text('Batalkan'),
                  ),
                ),
                const SizedBox(height: 8),
                TextButton(
                  onPressed: () => context.go('/'),
                  child: const Text('Kembali ke beranda'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
