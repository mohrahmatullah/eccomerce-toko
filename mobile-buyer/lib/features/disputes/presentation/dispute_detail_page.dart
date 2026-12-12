import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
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
          ? (_error != null
                ? DdkErrorState(message: _error!, onRetry: _load)
                : const DdkLoadingList(count: 3, height: 110))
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
                            identifier: 'dispute_status',
                            container: true,
                            child: DdkStatusPill(disputeStatusLabel(d.status)),
                          ),
                          const SizedBox(height: 12),
                          Text(
                            '${disputeReasons[d.reason] ?? d.reason} · diminta ${rupiah(d.requestedAmount)}',
                            style: Theme.of(context).textTheme.titleSmall
                                ?.copyWith(fontWeight: FontWeight.w600),
                          ),
                          const SizedBox(height: 8),
                          Text(d.description),
                        ],
                      ),
                    ),
                  ),
                  if (d.decisionNote != null) ...[
                    const SizedBox(height: 12),
                    Semantics(
                      identifier: 'dispute_decision_note',
                      container: true,
                      child: DdkNotice(
                        'Keputusan mediator: ${d.decisionNote}',
                        icon: Icons.gavel_outlined,
                      ),
                    ),
                  ],
                  if (d.refund != null) ...[
                    const SizedBox(height: 12),
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Semantics(
                              identifier: 'refund_status',
                              child: Text(
                                '${refundStatusLabels[d.refund!.status] ?? d.refund!.status} · ${rupiah(d.refund!.amount)}',
                                style: Theme.of(context).textTheme.titleSmall
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                            ),
                            if (d.refund!.awaitingBuyer) ...[
                              const SizedBox(height: 12),
                              Wrap(
                                spacing: 8,
                                runSpacing: 8,
                                children: [
                                  Semantics(
                                    identifier: 'refund_confirm_yes_btn',
                                    child: FilledButton(
                                      onPressed: enabled
                                          ? () => _act(
                                              () => ref
                                                  .read(disputesApiProvider)
                                                  .confirmRefund(
                                                    d.id,
                                                    received: true,
                                                  ),
                                            )
                                          : null,
                                      child: const Text(
                                        'Uang sudah saya terima',
                                      ),
                                    ),
                                  ),
                                  Semantics(
                                    identifier: 'refund_confirm_no_btn',
                                    child: OutlinedButton(
                                      onPressed: enabled
                                          ? () => _act(
                                              () => ref
                                                  .read(disputesApiProvider)
                                                  .confirmRefund(
                                                    d.id,
                                                    received: false,
                                                  ),
                                            )
                                          : null,
                                      child: const Text('Belum menerima'),
                                    ),
                                  ),
                                ],
                              ),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ],
                  const DdkSectionHeader('Percakapan'),
                  Semantics(
                    identifier: 'dispute_timeline',
                    container: true,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        _bubble(context, 'Diajukan · ${_clock(d.createdAt)}'),
                        for (final m in d.messages)
                          _bubble(
                            context,
                            '${m.mine ? 'Anda' : m.role}: ${m.body}',
                            mine: m.mine,
                          ),
                      ],
                    ),
                  ),
                  if (_error != null) ...[
                    const SizedBox(height: 8),
                    Semantics(
                      identifier: 'dispute_error',
                      container: true,
                      child: DdkNotice(
                        _error!,
                        icon: Icons.error_outline,
                        tone: DdkTone.danger,
                      ),
                    ),
                  ],
                  if (active) ...[
                    const SizedBox(height: 12),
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
                        style: FilledButton.styleFrom(
                          minimumSize: const Size.fromHeight(48),
                        ),
                        onPressed: enabled ? _send : null,
                        child: const Text('Kirim pesan'),
                      ),
                    ),
                  ],
                ],
              ),
            ),
    );
  }

  Widget _bubble(BuildContext context, String text, {bool mine = false}) =>
      Align(
        alignment: mine ? Alignment.centerRight : Alignment.centerLeft,
        child: Container(
          margin: const EdgeInsets.only(bottom: 8),
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: mine ? AppTokens.primarySoft : AppTokens.surface,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Text(text),
        ),
      );
}
