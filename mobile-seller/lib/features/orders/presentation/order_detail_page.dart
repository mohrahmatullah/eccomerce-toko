import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_map/flutter_map.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/map/ddk_map.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../onboarding/data/store_api.dart';
import '../../onboarding/presentation/onboarding_page.dart'
    show filePickerProvider;
import '../data/orders_api.dart';
import '../domain/order_models.dart';

/// Detail pesanan penjual. `PENDING_SELLER` = layar "Pesanan Baru" (hitung mundur, terima/tolak);
/// status lain menampilkan aksi tahap berikutnya. Nomor dan alamat penuh baru terbuka setelah diterima.
class OrderDetailPage extends ConsumerStatefulWidget {
  const OrderDetailPage({super.key, required this.orderId, this.now});
  final String orderId;
  final DateTime Function()? now;

  @override
  ConsumerState<OrderDetailPage> createState() => _OrderDetailPageState();
}

class _OrderDetailPageState extends ConsumerState<OrderDetailPage> {
  OrderDetail? _d;
  String? _error;
  var _busy = false;
  Timer? _tick;

  DateTime _now() => (widget.now ?? DateTime.now)();

  @override
  void initState() {
    super.initState();
    _load();
    _tick = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _tick?.cancel();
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

  Future<void> _act(Future<void> Function(OrdersApi api) f) async {
    setState(() => _busy = true);
    final messenger = ScaffoldMessenger.of(context);
    try {
      await f(ref.read(ordersApiProvider));
    } on ApiException catch (e) {
      if (e.code == 'INSUFFICIENT_STOCK') {
        if (mounted) await _stockConflict();
      } else {
        messenger.showSnackBar(SnackBar(content: Text(e.message)));
      }
    }
    if (mounted) setState(() => _busy = false);
    await _load();
  }

  Future<void> _stockConflict() => showDialog<void>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Semantics(
        identifier: 'stock_conflict_dialog',
        child: const Text('Stok tidak mencukupi'),
      ),
      content: const Text('Sesuaikan stok produk atau tolak pesanan ini.'),
      actions: [
        TextButton(
          onPressed: () {
            Navigator.pop(ctx);
            context.push('/products');
          },
          child: const Text('Sesuaikan stok'),
        ),
        TextButton(
          onPressed: () async {
            Navigator.pop(ctx);
            await _act((a) => a.reject(widget.orderId, 'OUT_OF_STOCK'));
          },
          child: const Text('Tolak pesanan'),
        ),
      ],
    ),
  );

  Future<String?> _pickReason(
    String title,
    Map<String, String> reasons, {
    String? warning,
    required String prefix,
  }) => showDialog<String>(
    context: context,
    builder: (_) => _ReasonDialog(
      title: title,
      reasons: reasons,
      warning: warning,
      prefix: prefix,
    ),
  );

  Future<void> _reject() async {
    final r = await _pickReason(
      'Tolak pesanan',
      rejectReasons,
      prefix: 'reject_reason_',
    );
    if (r != null) await _act((a) => a.reject(widget.orderId, r));
  }

  Future<void> _cancel() async {
    final r = await _pickReason(
      'Batalkan pesanan',
      cancelReasons,
      warning: 'Pembatalan dapat menambah strike',
      prefix: 'cancel_reason_',
    );
    if (r != null) await _act((a) => a.cancel(widget.orderId, r));
  }

  Future<void> _failed(OrderDetail d) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => _FailedDialog(orderId: widget.orderId),
    );
    if (ok != true) return;
    await _load();
  }

  /// Titik antar pembeli di peta, hanya sejak ACCEPTED (server tidak mengirimnya sebelum itu).
  Widget _buyerMap(OrderDetail d) {
    final at = LatLng(d.deliveryLat!, d.deliveryLng!);
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: SizedBox(
        height: 180,
        child: DdkMap(
          semanticsId: 'order_buyer_map',
          label: 'Peta titik antar pembeli',
          center: at,
          initialZoom: 16,
          showCenterDot: false,
          markers: [
            Marker(
              point: at,
              width: 120,
              height: 76,
              child: const Column(
                children: [
                  Icon(Icons.home, size: 36, color: AppTokens.accent),
                  Text(
                    'Titik antar',
                    style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = _d;
    return Scaffold(
      appBar: AppBar(title: Text(d?.row.code ?? 'Pesanan')),
      body: _error != null && d == null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : d == null
          ? const DdkLoadingList(count: 3, height: 110)
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Semantics(
                            identifier: 'order_status',
                            container: true,
                            child: DdkStatusPill(
                              statusLabel(d.status),
                              tone: toneForOrderStatus(d.status),
                            ),
                          ),
                          if (d.status == 'PENDING_SELLER') ...[
                            const SizedBox(height: 12),
                            _countdown(d),
                          ],
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 12),
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            d.recipientName,
                            style: Theme.of(context).textTheme.titleSmall
                                ?.copyWith(fontWeight: FontWeight.w600),
                          ),
                          const SizedBox(height: 4),
                          Semantics(
                            identifier: 'order_buyer_phone',
                            child: Text(d.phone),
                          ),
                          Text(d.address),
                          if (d.hasDeliveryPoint) _buyerMap(d),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 12),
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          for (final i in d.items)
                            Padding(
                              padding: const EdgeInsets.only(bottom: 4),
                              child: Text(
                                '${formatQty(i.qty)} ${i.unit} ${i.name}',
                              ),
                            ),
                          const Divider(height: 24),
                          Semantics(
                            identifier: 'deliver_cash_text',
                            child: Text(
                              'Terima tunai ${rupiah(d.row.total)}',
                              style: Theme.of(context).textTheme.titleSmall
                                  ?.copyWith(fontWeight: FontWeight.w700),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                  if (_error != null) ...[
                    const SizedBox(height: 12),
                    DdkNotice(
                      _error!,
                      icon: Icons.error_outline,
                      tone: DdkTone.danger,
                    ),
                  ],
                  const SizedBox(height: 16),
                  ..._actions(d),
                ],
              ),
            ),
    );
  }

  Widget _countdown(OrderDetail d) {
    final end = d.row.expiresAt;
    final left = end == null ? Duration.zero : end.difference(_now());
    final secs = left.isNegative ? 0 : left.inSeconds;
    final m = (secs ~/ 60).toString().padLeft(2, '0');
    final s = (secs % 60).toString().padLeft(2, '0');
    return Semantics(
      identifier: 'new_order_countdown',
      child: Text(
        secs == 0 ? 'Waktu respons habis' : 'Sisa waktu $m:$s',
        style: Theme.of(context).textTheme.headlineSmall
            ?.copyWith(fontWeight: FontWeight.w700),
      ),
    );
  }

  List<Widget> _actions(OrderDetail d) {
    Widget btn(
      String id,
      String label,
      VoidCallback? onTap, {
      bool primary = false,
    }) => Padding(
      key: ValueKey(id),
      padding: const EdgeInsets.only(bottom: 8),
      child: Semantics(
        identifier: id,
        enabled: onTap != null,
        child: primary
            ? FilledButton(
                style: FilledButton.styleFrom(
                  backgroundColor: AppTokens.accent,
                  foregroundColor: AppTokens.onAccent,
                  minimumSize: const Size.fromHeight(52),
                ),
                onPressed: onTap,
                child: Text(label),
              )
            : OutlinedButton(onPressed: onTap, child: Text(label)),
      ),
    );
    final on = !_busy;
    switch (d.status) {
      case 'PENDING_SELLER':
        return [
          btn(
            'new_order_accept_btn',
            'Terima',
            on
                ? () => _act((a) => a.accept(widget.orderId, d.row.version))
                : null,
            primary: true,
          ),
          btn('new_order_reject_btn', 'Tolak', on ? _reject : null),
        ];
      case 'ACCEPTED':
        return [
          btn(
            'seller_preparing_btn',
            'Siapkan pesanan',
            on ? () => _act((a) => a.preparing(widget.orderId)) : null,
            primary: true,
          ),
          btn('seller_cancel_btn', 'Batalkan', on ? _cancel : null),
        ];
      case 'PREPARING':
        return [
          btn(
            'seller_dispatch_btn',
            'Mulai antar',
            on ? () => _act((a) => a.dispatch(widget.orderId)) : null,
            primary: true,
          ),
          btn('seller_cancel_btn', 'Batalkan', on ? _cancel : null),
        ];
      case 'OUT_FOR_DELIVERY':
        final wait = d.failedWaitLeft;
        return [
          if (d.handover != null)
            const Text('PIN dikirim ke pembeli', textAlign: TextAlign.center),
          btn(
            'seller_handover_btn',
            'Serah-terima (PIN/QR)',
            on
                ? () async {
                    await context.push('/orders/${widget.orderId}/handover');
                    await _load();
                  }
                : null,
            primary: true,
          ),
          btn(
            'seller_arrived_btn',
            'Saya sudah tiba',
            on ? () => _act((a) => a.location(widget.orderId)) : null,
          ),
          btn(
            'seller_failed_btn',
            'Pengantaran gagal',
            on && wait == 0 ? () => _failed(d) : null,
          ),
          if (wait > 0)
            Semantics(
              identifier: 'seller_failed_hint',
              child: Text('Tunggu $wait menit lagi'),
            ),
          btn('seller_cancel_btn', 'Batalkan', on ? _cancel : null),
        ];
      default:
        return const [];
    }
  }
}

class _ReasonDialog extends StatefulWidget {
  const _ReasonDialog({
    required this.title,
    required this.reasons,
    required this.prefix,
    this.warning,
  });
  final String title;
  final Map<String, String> reasons;
  final String prefix;
  final String? warning;

  @override
  State<_ReasonDialog> createState() => _ReasonDialogState();
}

class _ReasonDialogState extends State<_ReasonDialog> {
  String? _reason;

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(widget.title),
    content: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (widget.warning != null)
          Semantics(
            identifier: 'cancel_warning_text',
            child: Text(widget.warning!),
          ),
        RadioGroup<String>(
          groupValue: _reason,
          onChanged: (v) => setState(() => _reason = v),
          child: Column(
            children: [
              for (final e in widget.reasons.entries)
                Semantics(
                  identifier: '${widget.prefix}${e.key}',
                  child: RadioListTile<String>(
                    value: e.key,
                    title: Text(e.value),
                  ),
                ),
            ],
          ),
        ),
      ],
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: const Text('Kembali'),
      ),
      Semantics(
        identifier: 'reason_confirm_btn',
        child: FilledButton(
          onPressed: _reason == null
              ? null
              : () => Navigator.pop(context, _reason),
          child: const Text('Konfirmasi'),
        ),
      ),
    ],
  );
}

/// Bukti pengantaran gagal: catatan, upaya menghubungi, foto lokasi.
class _FailedDialog extends ConsumerStatefulWidget {
  const _FailedDialog({required this.orderId});
  final String orderId;

  @override
  ConsumerState<_FailedDialog> createState() => _FailedDialogState();
}

class _FailedDialogState extends ConsumerState<_FailedDialog> {
  final _note = TextEditingController();
  var _attempts = 1;
  KycFile? _photo;
  String? _error;
  var _busy = false;

  @override
  void dispose() {
    _note.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final id = widget.orderId;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final media = await ref
          .read(storeApiProvider)
          .upload(_photo!, 'DELIVERY_FAIL');
      await ref
          .read(ordersApiProvider)
          .deliveryFailed(
            id,
            note: _note.text.trim(),
            photoMediaId: media,
            contactAttempts: _attempts,
          );
      if (mounted) Navigator.pop(context, true);
    } on ApiException catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = e.message;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final ready = _note.text.trim().isNotEmpty && _photo != null && !_busy;
    return AlertDialog(
      title: const Text('Pengantaran gagal'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            identifier: 'failed_note_input',
            child: TextField(
              controller: _note,
              maxLength: 300,
              onChanged: (_) => setState(() {}),
              decoration: const InputDecoration(labelText: 'Catatan'),
            ),
          ),
          Row(
            children: [
              const Text('Upaya menghubungi'),
              IconButton(
                onPressed: _attempts > 0
                    ? () => setState(() => _attempts--)
                    : null,
                icon: const Icon(Icons.remove),
              ),
              Text('$_attempts'),
              IconButton(
                onPressed: () => setState(() => _attempts++),
                icon: const Icon(Icons.add),
              ),
            ],
          ),
          Semantics(
            identifier: 'failed_photo_btn',
            child: OutlinedButton(
              onPressed: () async {
                final f = await ref.read(filePickerProvider).pick();
                if (f != null) setState(() => _photo = f);
              },
              child: Text(
                _photo == null ? 'Ambil foto lokasi' : 'Foto terpilih',
              ),
            ),
          ),
          if (_error != null) Text(_error!),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context, false),
          child: const Text('Batal'),
        ),
        Semantics(
          identifier: 'failed_submit_btn',
          child: FilledButton(
            onPressed: ready ? _submit : null,
            child: const Text('Kirim'),
          ),
        ),
      ],
    );
  }
}
