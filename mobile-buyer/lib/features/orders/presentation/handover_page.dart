import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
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
          ? DdkErrorState(message: _error!, onRetry: _load)
          : h == null
          ? const DdkLoadingList(count: 2, height: 160)
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(24),
                      child: expired
                          ? Semantics(
                              identifier: 'handover_expired_text',
                              child: const DdkNotice(
                                'PIN kedaluwarsa, minta penjual menerbitkan ulang',
                                icon: Icons.schedule_outlined,
                                tone: DdkTone.danger,
                              ),
                            )
                          : Column(
                              children: [
                                Text(
                                  'PIN serah-terima',
                                  style: Theme.of(context).textTheme.bodyMedium
                                      ?.copyWith(
                                        color: AppTokens.mutedForeground,
                                      ),
                                ),
                                const SizedBox(height: 8),
                                Semantics(
                                  identifier: 'handover_pin_text',
                                  child: Text(
                                    h.pin ?? '',
                                    textAlign: TextAlign.center,
                                    style: Theme.of(context)
                                        .textTheme
                                        .displayMedium
                                        ?.copyWith(
                                          color: AppTokens.primary,
                                          fontWeight: FontWeight.w700,
                                          letterSpacing: 6,
                                        ),
                                  ),
                                ),
                                if (h.qrPayload != null) ...[
                                  const SizedBox(height: 16),
                                  Semantics(
                                    identifier: 'handover_qr',
                                    child: Center(
                                      child: QrImageView(
                                        data: h.qrPayload!,
                                        size: 200,
                                      ),
                                    ),
                                  ),
                                ],
                                const SizedBox(height: 12),
                                Semantics(
                                  identifier: 'handover_countdown',
                                  child: DdkStatusPill.warning('Berlaku $m:$s'),
                                ),
                              ],
                            ),
                    ),
                  ),
                  const SizedBox(height: 12),
                  Semantics(
                    identifier: 'handover_warning',
                    container: true,
                    child: DdkNotice(h.warning, icon: Icons.shield_outlined),
                  ),
                ],
              ),
            ),
    );
  }
}
