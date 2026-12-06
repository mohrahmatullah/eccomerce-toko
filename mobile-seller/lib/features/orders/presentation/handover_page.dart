import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../../../core/network/error_mapper.dart';
import '../data/orders_api.dart';
import '../domain/order_models.dart';

/// Serah-terima: penjual memasukkan PIN dari pembeli atau memindai QR di layar pembeli.
/// PIN tidak pernah dikirim ke penjual; server yang menilai PIN, jarak, dan kunci 30 menit.
class HandoverPage extends ConsumerStatefulWidget {
  const HandoverPage({super.key, required this.orderId});
  final String orderId;

  @override
  ConsumerState<HandoverPage> createState() => _HandoverPageState();
}

class _HandoverPageState extends ConsumerState<HandoverPage> {
  final _pin = TextEditingController();
  OrderDetail? _d;
  String? _error;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _pin.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final d = await ref.read(ordersApiProvider).detail(widget.orderId);
      if (mounted) setState(() => _d = d);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _deliver({String? pin, String? qr}) async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref
          .read(ordersApiProvider)
          .deliver(widget.orderId, pin: pin, qrPayload: qr);
      if (mounted) {
        context.canPop()
            ? context.pop()
            : context.go('/orders/${widget.orderId}');
      }
      return;
    } on ApiException catch (e) {
      _error = e.message;
    }
    if (mounted) setState(() => _busy = false);
    await _load();
  }

  Future<void> _scan() async {
    final raw = await Navigator.of(context)
        .push<String>(MaterialPageRoute(builder: (_) => const _ScanPage()));
    if (raw != null) await _deliver(qr: raw);
  }

  @override
  Widget build(BuildContext context) {
    final d = _d;
    final h = d?.handover;
    final locked = h?.lockedUntil != null;
    final valid = RegExp(r'^\d{6}$').hasMatch(_pin.text);
    return Scaffold(
      appBar: AppBar(title: const Text('Serah-terima')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (d != null)
              Semantics(
                identifier: 'deliver_cash_text',
                child: Text(
                  'Terima tunai ${rupiah(d.row.total)}',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
            const SizedBox(height: 12),
            if (locked)
              Semantics(
                identifier: 'deliver_lockout_text',
                child: const Text(
                  'Terlalu banyak percobaan. Coba lagi 30 menit.',
                ),
              )
            else if (h != null)
              Text('Sisa percobaan PIN: ${h.attemptsLeft}'),
            Semantics(
              identifier: 'deliver_pin_input',
              child: TextField(
                controller: _pin,
                enabled: !locked && !_busy,
                keyboardType: TextInputType.number,
                maxLength: 6,
                textInputAction: TextInputAction.done,
                onChanged: (_) => setState(() {}),
                onSubmitted: (v) {
                  if (RegExp(r'^\d{6}$').hasMatch(v) && !locked && !_busy) {
                    _deliver(pin: v);
                  }
                },
                decoration: const InputDecoration(
                  labelText: 'PIN dari pembeli (6 digit)',
                ),
              ),
            ),
            if (_error != null)
              Semantics(identifier: 'deliver_error_text', child: Text(_error!)),
            const SizedBox(height: 8),
            Semantics(
              identifier: 'deliver_submit_btn',
              child: FilledButton(
                onPressed: valid && !locked && !_busy
                    ? () => _deliver(pin: _pin.text)
                    : null,
                child: const Text('Verifikasi PIN'),
              ),
            ),
            const SizedBox(height: 8),
            Semantics(
              identifier: 'deliver_scan_qr_btn',
              child: OutlinedButton(
                onPressed: locked || _busy ? null : _scan,
                child: const Text('Pindai QR pembeli'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ScanPage extends StatelessWidget {
  const _ScanPage();

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Pindai QR')),
    body: MobileScanner(
      onDetect: (capture) {
        final v = capture.barcodes.firstOrNull?.rawValue;
        if (v != null) Navigator.of(context).pop(v);
      },
    ),
  );
}
