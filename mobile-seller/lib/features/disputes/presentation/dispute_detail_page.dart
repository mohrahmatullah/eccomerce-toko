import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../onboarding/data/store_api.dart';
import '../../onboarding/presentation/onboarding_page.dart'
    show filePickerProvider;
import '../../orders/domain/order_models.dart' show rupiah;
import '../data/disputes_api.dart';
import '../domain/dispute_models.dart';

class DisputeDetailPage extends ConsumerStatefulWidget {
  const DisputeDetailPage({super.key, required this.disputeId});
  final String disputeId;

  @override
  ConsumerState<DisputeDetailPage> createState() => _DisputeDetailPageState();
}

class _DisputeDetailPageState extends ConsumerState<DisputeDetailPage> {
  final _message = TextEditingController();
  final _note = TextEditingController();
  final _media = <String>[];
  Dispute? _d;
  String? _error;
  var _contesting = false;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _message.dispose();
    _note.dispose();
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
      _contesting = false;
    } on ApiException catch (e) {
      _error = e.message;
    }
    if (mounted) setState(() => _busy = false);
    await _load();
  }

  Future<void> _addPhoto() async {
    final f = await ref.read(filePickerProvider).pick();
    if (f == null || !mounted) return;
    try {
      final id = await ref.read(storeApiProvider).upload(f, 'DISPUTE_PHOTO');
      if (mounted) setState(() => _media.add(id));
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = _d;
    final api = ref.read(disputesApiProvider);
    final enabled = !isOffline(ref) && !_busy;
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
                            identifier: 'seller_dispute_status',
                            container: true,
                            child: DdkStatusPill(statusLabel(d.status)),
                          ),
                          const SizedBox(height: 12),
                          Text(
                            '${reasonLabels[d.reason] ?? d.reason} · diminta ${rupiah(d.requestedAmount)}',
                            style: Theme.of(context).textTheme.titleSmall
                                ?.copyWith(fontWeight: FontWeight.w600),
                          ),
                          const SizedBox(height: 8),
                          Text(d.description),
                        ],
                      ),
                    ),
                  ),
                  if (d.canRespond) ...[
                    const SizedBox(height: 12),
                    Semantics(
                      identifier: 'seller_dispute_deadline',
                      container: true,
                      child: DdkNotice(
                        '${remaining(d.sellerDeadline, DateTime.now())} untuk menanggapi',
                        icon: Icons.schedule_outlined,
                      ),
                    ),
                  ],
                  if (d.messages.isNotEmpty) ...[
                    const DdkSectionHeader('Percakapan'),
                    for (final m in d.messages)
                      Container(
                        margin: const EdgeInsets.only(bottom: 8),
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: AppTokens.surface,
                          borderRadius: BorderRadius.circular(12),
                        ),
                        child: Text(m),
                      ),
                  ],
                  if (_error != null)
                    Semantics(
                      identifier: 'seller_dispute_error',
                      container: true,
                      child: Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: DdkNotice(
                          _error!,
                          icon: Icons.error_outline,
                          tone: DdkTone.danger,
                        ),
                      ),
                    ),
                  const SizedBox(height: 12),
                  if (d.canRespond && !_contesting)
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        Semantics(
                          identifier: 'seller_dispute_accept_btn',
                          child: FilledButton(
                            onPressed: enabled
                                ? () => _act(() => api.accept(d.id))
                                : null,
                            child: const Text('Setuju refund'),
                          ),
                        ),
                        Semantics(
                          identifier: 'seller_dispute_contest_btn',
                          child: OutlinedButton(
                            onPressed: enabled
                                ? () => setState(() => _contesting = true)
                                : null,
                            child: const Text('Bantah'),
                          ),
                        ),
                      ],
                    ),
                  if (d.canRespond && _contesting) ...[
                    Semantics(
                      identifier: 'seller_dispute_message',
                      child: TextField(
                        controller: _message,
                        maxLines: 3,
                        maxLength: 1000,
                        decoration: const InputDecoration(
                          labelText: 'Alasan bantahan',
                        ),
                      ),
                    ),
                    Semantics(
                      identifier: 'seller_dispute_photo_count',
                      child: Text('Foto bukti: ${_media.length}'),
                    ),
                    const SizedBox(height: 8),
                    Semantics(
                      identifier: 'seller_dispute_add_photo',
                      child: OutlinedButton(
                        onPressed: enabled ? _addPhoto : null,
                        child: const Text('Tambah foto'),
                      ),
                    ),
                    const SizedBox(height: 8),
                    Semantics(
                      identifier: 'seller_dispute_submit_btn',
                      child: FilledButton(
                        style: FilledButton.styleFrom(
                          minimumSize: const Size.fromHeight(48),
                        ),
                        onPressed: enabled
                            ? () => _act(
                                () => api.contest(
                                  d.id,
                                  _message.text.trim(),
                                  _media,
                                ),
                              )
                            : null,
                        child: const Text('Kirim bantahan'),
                      ),
                    ),
                  ],
                  if (d.status == 'SELLER_RESPONDED')
                    Semantics(
                      identifier: 'seller_dispute_waiting',
                      container: true,
                      child: const DdkNotice(
                        'Bantahan terkirim, menunggu mediator.',
                        icon: Icons.hourglass_empty,
                      ),
                    ),
                  if (d.refund != null) ...[
                    const SizedBox(height: 12),
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Semantics(
                              identifier: 'seller_refund_status',
                              child: Text(
                                '${refundLabels[d.refund!.status] ?? d.refund!.status} · ${rupiah(d.refund!.amount)}',
                                style: Theme.of(context).textTheme.titleSmall
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                            ),
                            if (d.refund!.canMarkPaid) ...[
                              const SizedBox(height: 8),
                              Semantics(
                                identifier: 'seller_refund_note',
                                child: TextField(
                                  controller: _note,
                                  maxLength: 300,
                                  decoration: const InputDecoration(
                                    labelText: 'Catatan pembayaran',
                                  ),
                                ),
                              ),
                              Semantics(
                                identifier: 'seller_refund_mark_paid_btn',
                                child: FilledButton(
                                  style: FilledButton.styleFrom(
                                    minimumSize: const Size.fromHeight(48),
                                  ),
                                  onPressed: enabled
                                      ? () => _act(
                                          () => api.markPaid(
                                            d.refund!.id,
                                            _note.text.trim(),
                                          ),
                                        )
                                      : null,
                                  child: const Text('Tandai sudah dibayar'),
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ],
                  if (d.canPickUpReturn) ...[
                    const SizedBox(height: 12),
                    Semantics(
                      identifier: 'seller_return_picked_up_btn',
                      child: OutlinedButton(
                        onPressed: enabled
                            ? () => _act(() => api.returnPickedUp(d.id))
                            : null,
                        child: const Text('Barang retur sudah diambil'),
                      ),
                    ),
                  ],
                ],
              ),
            ),
    );
  }
}
