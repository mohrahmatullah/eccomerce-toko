import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../cart/domain/cart_models.dart';
import '../../orders/data/orders_api.dart';
import '../../orders/domain/order_models.dart';
import '../data/disputes_api.dart';
import '../domain/dispute_models.dart';

enum UploadState { uploading, retrying, done, failed }

class _Evidence {
  _Evidence(this.file);
  final EvidenceFile file;
  UploadState state = UploadState.uploading;
  String? mediaId;
  String? error;
}

/// Form komplain: alasan, deskripsi, nominal, bukti foto. Unggah gagal karena jaringan diantre ulang
/// otomatis ("Mengunggah ulang…"); setelah percobaan habis tersedia tombol coba lagi.
class DisputeFormPage extends ConsumerStatefulWidget {
  const DisputeFormPage({super.key, required this.orderId});
  final String orderId;

  @override
  ConsumerState<DisputeFormPage> createState() => _DisputeFormPageState();
}

class _DisputeFormPageState extends ConsumerState<DisputeFormPage> {
  static const _attempts = 3;
  final _description = TextEditingController();
  final _amount = TextEditingController();
  final _evidence = <_Evidence>[];
  OrderDetail? _order;
  String? _reason;
  String? _descError;
  String? _reasonError;
  String? _photoError;
  String? _amountError;
  String? _error;
  var _busy = false;
  late final String _key;

  @override
  void initState() {
    super.initState();
    _key = ref.read(idempotencyKeyProvider)();
    _load();
  }

  @override
  void dispose() {
    _description.dispose();
    _amount.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final d = await ref.read(ordersApiProvider).detail(widget.orderId);
      if (!mounted) return;
      setState(() {
        _order = d;
        _amount.text = '${d.summary.total}';
      });
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _add() async {
    final f = await ref.read(evidencePickerProvider).pick();
    if (f == null || !mounted) return;
    final e = _Evidence(f);
    setState(() {
      _evidence.add(e);
      _photoError = null;
    });
    await _upload(e);
  }

  Future<void> _upload(_Evidence e) async {
    final api = ref.read(disputesApiProvider);
    final delay = ref.read(uploadRetryDelayProvider);
    for (var i = 1; i <= _attempts; i++) {
      if (!mounted) return;
      setState(
        () => e.state = i == 1 ? UploadState.uploading : UploadState.retrying,
      );
      try {
        e.mediaId = await api.uploadEvidence(e.file);
        if (mounted) setState(() => e.state = UploadState.done);
        return;
      } on ApiException catch (x) {
        if (!x.isNetwork || i == _attempts) {
          if (mounted) {
            setState(() {
              e.state = UploadState.failed;
              e.error = x.message;
            });
          }
          return;
        }
        if (mounted) setState(() => e.state = UploadState.retrying);
        await Future<void>.delayed(delay);
      }
    }
  }

  bool get _uploading => _evidence.any(
    (e) => e.state == UploadState.uploading || e.state == UploadState.retrying,
  );

  Future<void> _submit() async {
    final o = _order;
    if (o == null) return;
    final done = [
      for (final e in _evidence)
        if (e.state == UploadState.done) e.mediaId!,
    ];
    final amount = int.tryParse(_amount.text.trim()) ?? 0;
    setState(() {
      _descError = validateDescription(_description.text);
      _reasonError = _reason == null ? 'Pilih alasan komplain.' : null;
      _photoError =
          _reason != null &&
              !reasonsWithoutPhoto.contains(_reason) &&
              done.isEmpty
          ? 'Minimal 1 foto bukti.'
          : null;
      _amountError = amount < 1 || amount > o.summary.total
          ? 'Nominal harus 1 sampai ${rupiah(o.summary.total)}.'
          : null;
    });
    if (_descError != null ||
        _reasonError != null ||
        _photoError != null ||
        _amountError != null) {
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref
          .read(disputesApiProvider)
          .open(
            widget.orderId,
            reason: _reason!,
            description: _description.text.trim(),
            requestedAmount: amount,
            mediaIds: done,
            key: _key,
          );
      if (mounted) context.go('/disputes');
    } on ApiException catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = e.message;
        });
      }
    }
  }

  String _stateText(_Evidence e) => switch (e.state) {
    UploadState.uploading => 'Mengunggah…',
    UploadState.retrying => 'Mengunggah ulang…',
    UploadState.done => 'Terunggah',
    UploadState.failed => e.error ?? 'Gagal mengunggah',
  };

  @override
  Widget build(BuildContext context) {
    final offline = isOffline(ref);
    final canSubmit = !offline && !_busy && !_uploading && _order != null;
    return Scaffold(
      appBar: AppBar(title: const Text('Ajukan komplain')),
      body: _order == null && _error != null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (offline)
                    Semantics(
                      identifier: 'offline_banner',
                      container: true,
                      child: const Padding(
                        padding: EdgeInsets.only(bottom: 12),
                        child: DdkNotice(
                          'Anda sedang offline',
                          icon: Icons.wifi_off_outlined,
                        ),
                      ),
                    ),
                  const DdkSectionHeader('Alasan'),
                  Card(
                    child: RadioGroup<String>(
                      groupValue: _reason,
                      onChanged: (v) => setState(() {
                        _reason = v;
                        _reasonError = null;
                      }),
                      child: Column(
                        children: [
                          for (final e in disputeReasons.entries)
                            Semantics(
                              identifier: 'dispute_reason_${e.key}',
                              child: RadioListTile<String>(
                                value: e.key,
                                title: Text(e.value),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                  if (_reasonError != null)
                    Semantics(
                      identifier: 'dispute_error_reason',
                      child: Text(
                        _reasonError!,
                        style: Theme.of(context).textTheme.bodySmall
                            ?.copyWith(color: AppTokens.danger),
                      ),
                    ),
                  const SizedBox(height: 8),
                  Semantics(
                    identifier: 'dispute_description',
                    child: TextField(
                      controller: _description,
                      maxLines: 4,
                      maxLength: descriptionMax,
                      decoration: InputDecoration(
                        labelText: 'Deskripsi masalah',
                        errorText: _descError,
                      ),
                    ),
                  ),
                  if (_descError != null)
                    Semantics(
                      identifier: 'dispute_error_description',
                      child: Text(
                        _descError!,
                        style: Theme.of(context).textTheme.bodySmall
                            ?.copyWith(color: AppTokens.danger),
                      ),
                    ),
                  Semantics(
                    identifier: 'dispute_amount',
                    child: TextField(
                      controller: _amount,
                      keyboardType: TextInputType.number,
                      decoration: InputDecoration(
                        labelText: 'Nominal refund (Rp)',
                        errorText: _amountError,
                      ),
                    ),
                  ),
                  const SizedBox(height: 12),
                  DdkSectionHeader(
                    'Bukti foto (${_evidence.length}/$maxPhotos)',
                  ),
                  for (var i = 0; i < _evidence.length; i++)
                    Row(
                      children: [
                        Expanded(
                          child: Semantics(
                            identifier: 'dispute_upload_state_$i',
                            child: Text(
                              '${_evidence[i].file.name}: ${_stateText(_evidence[i])}',
                            ),
                          ),
                        ),
                        if (_evidence[i].state == UploadState.failed)
                          Semantics(
                            identifier: 'dispute_upload_retry',
                            child: TextButton(
                              onPressed: () => _upload(_evidence[i]),
                              child: const Text('Coba lagi'),
                            ),
                          ),
                      ],
                    ),
                  if (_photoError != null)
                    Semantics(
                      identifier: 'dispute_error_photo',
                      child: Text(
                        _photoError!,
                        style: Theme.of(context).textTheme.bodySmall
                            ?.copyWith(color: AppTokens.danger),
                      ),
                    ),
                  Semantics(
                    identifier: 'dispute_add_photo',
                    child: OutlinedButton(
                      onPressed: _evidence.length >= maxPhotos ? null : _add,
                      child: const Text('Tambah foto'),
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
                  const SizedBox(height: 16),
                  Semantics(
                    identifier: 'dispute_submit_btn',
                    enabled: canSubmit,
                    child: FilledButton(
                      style: FilledButton.styleFrom(
                        backgroundColor: AppTokens.accent,
                        foregroundColor: AppTokens.onAccent,
                        minimumSize: const Size.fromHeight(52),
                      ),
                      onPressed: canSubmit ? _submit : null,
                      child: const Text('Kirim komplain'),
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
