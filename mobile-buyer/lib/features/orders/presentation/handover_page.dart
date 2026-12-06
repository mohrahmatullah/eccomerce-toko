import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../../../core/network/error_mapper.dart';
import '../data/orders_api.dart';
import '../data/secure_screen.dart';
import '../domain/order_models.dart';

final secureScreenProvider = Provider<SecureScreen>(
  (_) => const SecureScreen(),
);

/// PIN serah-terima: diambil dari server setiap dibuka (tidak disimpan di perangkat), `FLAG_SECURE` aktif.
class HandoverPage extends ConsumerStatefulWidget {
  const HandoverPage({super.key, required this.orderId, this.now});
  final String orderId;
  final DateTime Function()? now;

  @override
  ConsumerState<HandoverPage> createState() => _HandoverPageState();
}

class _HandoverPageState extends ConsumerState<HandoverPage> {
  Handover? _h;
  String? _error;
  Timer? _tick;
  late final SecureScreen _secure;

  DateTime _now() => (widget.now ?? DateTime.now)();

  @override
  void initState() {
    super.initState();
    _secure = ref.read(secureScreenProvider);
    _secure.enable();
    _load();
    _tick = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _tick?.cancel();
    _secure.disable();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final h = await ref.read(ordersApiProvider).handover(widget.orderId);
      if (mounted) setState(() => _h = h);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final h = _h;
    final left = h == null ? Duration.zero : h.expiresAt.difference(_now());
    final expired = h != null && (h.expired || left.isNegative);
    final m = left.inMinutes.clamp(0, 9999).toString().padLeft(2, '0');
    final s = (left.inSeconds % 60).abs().toString().padLeft(2, '0');
    return Scaffold(
      appBar: AppBar(title: const Text('PIN serah-terima')),
      body: _error != null
          ? Center(child: Text(_error!))
          : h == null
          ? const Center(child: CircularProgressIndicator())
          : Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (expired)
                    Semantics(
                      identifier: 'handover_expired_text',
                      child: const Text(
                        'PIN kedaluwarsa, minta penjual menerbitkan ulang',
                      ),
                    )
                  else ...[
                    Semantics(
                      identifier: 'handover_pin_text',
                      child: Text(
                        h.pin ?? '',
                        textAlign: TextAlign.center,
                        style: Theme.of(context).textTheme.displayMedium,
                      ),
                    ),
                    const SizedBox(height: 16),
                    if (h.qrPayload != null)
                      Semantics(
                        identifier: 'handover_qr',
                        child: Center(
                          child: QrImageView(data: h.qrPayload!, size: 200),
                        ),
                      ),
                    const SizedBox(height: 8),
                    Semantics(
                      identifier: 'handover_countdown',
                      child: Text('Berlaku $m:$s', textAlign: TextAlign.center),
                    ),
                  ],
                  const SizedBox(height: 16),
                  Semantics(
                    identifier: 'handover_warning',
                    child: Text(h.warning, textAlign: TextAlign.center),
                  ),
                ],
              ),
            ),
    );
  }
}
