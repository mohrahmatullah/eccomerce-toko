import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_map/flutter_map.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../core/map/ddk_map.dart';
import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../cart/domain/cart_models.dart';
import '../data/orders_api.dart';
import '../domain/order_models.dart';

String _clock(DateTime t) =>
    '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')} WIB';

class OrderDetailPage extends ConsumerStatefulWidget {
  const OrderDetailPage({super.key, required this.orderId});
  final String orderId;

  @override
  ConsumerState<OrderDetailPage> createState() => _OrderDetailPageState();
}

class _OrderDetailPageState extends ConsumerState<OrderDetailPage> {
  OrderDetail? _d;
  String? _error;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final d = await ref.read(ordersApiProvider).detail(widget.orderId);
      if (mounted) setState(() => _d = d);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _cancel(OrderDetail d) async {
    final reason = await showDialog<String>(
      context: context,
      builder: (_) => CancelDialog(impact: d.cancelImpact),
    );
    if (reason == null || !mounted) return;
    await _act(() => ref.read(ordersApiProvider).cancel(d.summary.id, reason));
  }

  Future<void> _act(Future<void> Function() f) async {
    setState(() => _busy = true);
    final messenger = ScaffoldMessenger.of(context);
    try {
      await f();
    } on ApiException catch (e) {
      messenger.showSnackBar(SnackBar(content: Text(e.message)));
    }
    if (mounted) setState(() => _busy = false);
    await _load();
  }

  Future<void> _confirm(OrderDetail d) async {
    await _act(() => ref.read(ordersApiProvider).confirmReceived(d.summary.id));
    if (mounted && _d?.status == 'COMPLETED') {
      await showDialog<void>(
        context: context,
        builder: (dialogContext) => AlertDialog(
          title: Semantics(
            identifier: 'review_prompt',
            child: const Text('Beri ulasan'),
          ),
          content: const Text('Terima kasih! Bagikan pengalaman Anda.'),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: const Text('Nanti'),
            ),
            Semantics(
              identifier: 'review_prompt_open',
              child: FilledButton(
                onPressed: () {
                  Navigator.of(dialogContext).pop();
                  _openReview(d);
                },
                child: const Text('Beri ulasan'),
              ),
            ),
          ],
        ),
      );
    }
  }

  Future<void> _openReview(OrderDetail d) async {
    final sent = await context.push<bool>('/orders/${d.summary.id}/review');
    if (sent == true) await _load();
  }

  Widget _deliveryMap(OrderDetail d) {
    final p = d.deliveryPoint!;
    final at = LatLng(p.lat, p.lng);
    return Padding(
      padding: const EdgeInsets.only(bottom: 16),
      child: SizedBox(
        height: 200,
        child: DdkMap(
          semanticsId: 'order_map',
          label: 'Peta titik antar',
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
    final offline = isOffline(ref);
    final enabled = !offline && !_busy;
    return Scaffold(
      appBar: AppBar(title: Text(d?.summary.code ?? 'Pesanan')),
      body: _error != null && d == null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : d == null
          ? const DdkLoadingList(count: 3, height: 110)
          : ListView(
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
                        const SizedBox(height: 12),
                        Semantics(
                          identifier: 'order_timeline',
                          container: true,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              for (final t in d.timeline)
                                Padding(
                                  padding: const EdgeInsets.only(bottom: 4),
                                  child: Text(
                                    '${statusLabel(t.to)} · ${_clock(t.at)}',
                                    style: Theme.of(context).textTheme.bodySmall
                                        ?.copyWith(
                                          color: AppTokens.mutedForeground,
                                        ),
                                  ),
                                ),
                            ],
                          ),
                        ),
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
                        Text(
                          'Total ${rupiah(d.summary.total)} · bayar tunai (COD)',
                          style: Theme.of(context).textTheme.titleSmall
                              ?.copyWith(fontWeight: FontWeight.w700),
                        ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(height: 16),
                if (d.showsMap) _deliveryMap(d),
                if (d.whatsappVisible)
                  Semantics(
                    identifier: 'order_whatsapp_btn',
                    child: OutlinedButton(
                      onPressed: () => launchUrl(
                        Uri.parse(
                          'https://wa.me/${d.sellerPhone!.replaceAll('+', '')}',
                        ),
                        mode: LaunchMode.externalApplication,
                      ),
                      child: const Text('Hubungi via WhatsApp'),
                    ),
                  ),
                if (d.status == 'OUT_FOR_DELIVERY')
                  Semantics(
                    identifier: 'order_pin_btn',
                    child: FilledButton(
                      style: FilledButton.styleFrom(
                        backgroundColor: AppTokens.accent,
                        foregroundColor: AppTokens.onAccent,
                        minimumSize: const Size.fromHeight(52),
                      ),
                      onPressed: enabled
                          ? () => context.push('/orders/${d.summary.id}/pin')
                          : null,
                      child: const Text('Tampilkan PIN serah-terima'),
                    ),
                  ),
                if (d.status == 'DELIVERED_PAID')
                  Semantics(
                    identifier: 'order_confirm_received_btn',
                    child: FilledButton(
                      style: FilledButton.styleFrom(
                        backgroundColor: AppTokens.accent,
                        foregroundColor: AppTokens.onAccent,
                        minimumSize: const Size.fromHeight(52),
                      ),
                      onPressed: enabled ? () => _confirm(d) : null,
                      child: const Text('Pesanan Diterima Baik'),
                    ),
                  ),
                if (d.canReview)
                  Semantics(
                    identifier: 'order_review_btn',
                    child: OutlinedButton(
                      onPressed: enabled ? () => _openReview(d) : null,
                      child: const Text('Beri ulasan'),
                    ),
                  ),
                if (d.complaintOpen(DateTime.now()))
                  Semantics(
                    identifier: 'order_dispute_btn',
                    child: OutlinedButton(
                      onPressed: enabled
                          ? () =>
                                context.push('/orders/${d.summary.id}/dispute')
                          : null,
                      child: const Text('Ajukan komplain'),
                    ),
                  )
                else if (d.status == 'DELIVERED_PAID')
                  Semantics(
                    identifier: 'dispute_window_closed_text',
                    child: const Text('Batas waktu komplain sudah lewat'),
                  ),
                if (d.hasDispute)
                  Semantics(
                    identifier: 'order_disputes_btn',
                    child: OutlinedButton(
                      onPressed: () => context.push('/disputes'),
                      child: const Text('Lihat sengketa'),
                    ),
                  ),
                if (d.canCancel)
                  Semantics(
                    identifier: 'order_cancel_btn',
                    child: OutlinedButton(
                      onPressed: enabled ? () => _cancel(d) : null,
                      child: const Text('Batalkan'),
                    ),
                  ),
              ],
            ),
    );
  }
}

/// Dialog batal: alasan wajib; dampak strike dari server disebut sebelum konfirmasi aktif.
class CancelDialog extends StatefulWidget {
  const CancelDialog({super.key, required this.impact});
  final String impact;

  @override
  State<CancelDialog> createState() => _CancelDialogState();
}

class _CancelDialogState extends State<CancelDialog> {
  String? _reason;

  @override
  Widget build(BuildContext context) {
    final impact = widget.impact == 'STRIKE'
        ? 'Pembatalan ini akan mendapat 1 strike'
        : 'Pembatalan ini tidak menambah strike';
    return AlertDialog(
      title: const Text('Batalkan pesanan?'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(identifier: 'cancel_impact_text', child: Text(impact)),
          RadioGroup<String>(
            groupValue: _reason,
            onChanged: (v) => setState(() => _reason = v),
            child: Column(
              children: [
                for (final e in cancelReasons.entries)
                  Semantics(
                    identifier: 'cancel_reason_${e.key}',
                    child: RadioListTile<String>(
                      value: e.key,
                      title: Text(e.value),
                    ),
                  ),
              ],
            ),
          ),
          if (_reason == null) const Text('Pilih alasan pembatalan'),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('Kembali'),
        ),
        Semantics(
          identifier: 'cancel_confirm_btn',
          enabled: _reason != null,
          child: FilledButton(
            onPressed: _reason == null
                ? null
                : () => Navigator.of(context).pop(_reason),
            child: const Text('Batalkan pesanan'),
          ),
        ),
      ],
    );
  }
}
