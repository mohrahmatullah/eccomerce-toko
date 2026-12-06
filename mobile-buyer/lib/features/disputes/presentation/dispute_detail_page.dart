import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../cart/domain/cart_models.dart';
import '../data/disputes_api.dart';
import '../domain/dispute_models.dart';

String _clock(DateTime t) =>
    '${t.day}/${t.month} ${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';

class DisputeDetailPage extends ConsumerStatefulWidget {
  const DisputeDetailPage({super.key, required this.disputeId});
  final String disputeId;

  @override
  ConsumerState<DisputeDetailPage> createState() => _DisputeDetailPageState();
}

class _DisputeDetailPageState extends ConsumerState<DisputeDetailPage> {
  final _message = TextEditingController();
  Dispute? _d;
  String? _error;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _message.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final d = await ref.read(disputesApiProvider).detail(widget.disputeId);
      if (mounted) setState(() => _d = d);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _act(Future<void> Function() f) async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await f();
    } on ApiException catch (e) {
      _error = e.message;
    }
    if (mounted) setState(() => _busy = false);
    await _load();
  }

  Future<void> _send() async {
    final text = _message.text.trim();
    if (text.isEmpty) return;
    await _act(
      () => ref.read(disputesApiProvider).message(widget.disputeId, text),
    );
    _message.clear();
  }

  @override
  Widget build(BuildContext context) {
    final d = _d;
    final enabled = !isOffline(ref) && !_busy;
    final active =
        d != null &&
        const {'OPEN', 'SELLER_RESPONDED', 'UNDER_REVIEW'}.contains(d.status);
    return Scaffold(
      appBar: AppBar(title: Text(d?.orderCode ?? 'Sengketa')),
      body: d == null
          ? Center(
              child: _error != null
                  ? Text(_error!)
                  : const CircularProgressIndicator(),
            )
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                Semantics(
                  identifier: 'dispute_status',
                  child: Text(
                    disputeStatusLabel(d.status),
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
                Text(
                  '${disputeReasons[d.reason] ?? d.reason} · diminta ${rupiah(d.requestedAmount)}',
                ),
                const SizedBox(height: 8),
                Text(d.description),
                if (d.decisionNote != null)
                  Semantics(
                    identifier: 'dispute_decision_note',
                    child: Text('Keputusan mediator: ${d.decisionNote}'),
                  ),
                if (d.refund != null) ...[
                  const SizedBox(height: 12),
                  Semantics(
                    identifier: 'refund_status',
                    child: Text(
                      '${refundStatusLabels[d.refund!.status] ?? d.refund!.status} · ${rupiah(d.refund!.amount)}',
                    ),
                  ),
                  if (d.refund!.awaitingBuyer)
                    Row(
                      children: [
                        Semantics(
                          identifier: 'refund_confirm_yes_btn',
                          child: FilledButton(
                            onPressed: enabled
                                ? () => _act(
                                    () => ref
                                        .read(disputesApiProvider)
                                        .confirmRefund(d.id, received: true),
                                  )
                                : null,
                            child: const Text('Uang sudah saya terima'),
                          ),
                        ),
                        const SizedBox(width: 8),
                        Semantics(
                          identifier: 'refund_confirm_no_btn',
                          child: OutlinedButton(
                            onPressed: enabled
                                ? () => _act(
                                    () => ref
                                        .read(disputesApiProvider)
                                        .confirmRefund(d.id, received: false),
                                  )
                                : null,
                            child: const Text('Belum menerima'),
                          ),
                        ),
                      ],
                    ),
                ],
                const SizedBox(height: 12),
                Semantics(
                  identifier: 'dispute_timeline',
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Diajukan · ${_clock(d.createdAt)}'),
                      for (final m in d.messages)
                        Text('${m.mine ? 'Anda' : m.role}: ${m.body}'),
                    ],
                  ),
                ),
                if (_error != null)
                  Semantics(identifier: 'dispute_error', child: Text(_error!)),
                if (active) ...[
                  Semantics(
                    identifier: 'dispute_message_input',
                    child: TextField(
                      controller: _message,
                      maxLength: 500,
                      decoration: const InputDecoration(labelText: 'Pesan'),
                    ),
                  ),
                  Semantics(
                    identifier: 'dispute_send_btn',
                    child: FilledButton(
                      onPressed: enabled ? _send : null,
                      child: const Text('Kirim pesan'),
                    ),
                  ),
                ],
              ],
            ),
    );
  }
}
