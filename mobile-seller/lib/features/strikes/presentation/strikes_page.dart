import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../data/strikes_api.dart';
import '../domain/strike_models.dart';

/// Layar Strike penjual: daftar strike toko, banner peringatan, jalur banding.
class StrikesPage extends ConsumerStatefulWidget {
  const StrikesPage({super.key});

  @override
  ConsumerState<StrikesPage> createState() => _StrikesPageState();
}

class _StrikesPageState extends ConsumerState<StrikesPage> {
  StrikeSummary? _data;
  String? _error;
  String? _info;
  final _reason = TextEditingController();
  var _appealOpen = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _reason.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final r = await ref.read(strikesApiProvider).list();
      if (mounted) setState(() => _data = r);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _appeal() async {
    try {
      await ref.read(strikesApiProvider).appeal(_reason.text.trim());
      if (!mounted) return;
      setState(() {
        _info = 'Banding terkirim. Tim kami akan meninjau.';
        _error = null;
        _appealOpen = false;
        _reason.clear();
      });
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = _data;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Strike'),
        leading: BackButton(onPressed: () => context.go('/')),
      ),
      body: _error != null && d == null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : d == null
          ? const DdkLoadingList()
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (d.warning)
                    Semantics(
                      identifier: 'strikes_warning_banner',
                      container: true,
                      child: const Padding(
                        padding: EdgeInsets.only(bottom: 12),
                        child: DdkNotice(
                          'Satu strike lagi menangguhkan toko Anda',
                          icon: Icons.warning_amber_outlined,
                          tone: DdkTone.danger,
                        ),
                      ),
                    ),
                  if (d.items.isEmpty)
                    Semantics(
                      identifier: 'strikes_empty_text',
                      container: true,
                      child: const DdkEmptyState(
                        icon: Icons.verified_outlined,
                        title: 'Belum ada strike',
                        message: 'Pertahankan respons cepat dan pengantaran tepat waktu.',
                      ),
                    )
                  else
                    Semantics(
                      identifier: 'strikes_list',
                      child: Column(
                        children: [
                          for (final s in d.items)
                            Semantics(
                              identifier: 'strike_item_${s.id}',
                              child: Card(
                                child: Padding(
                                  padding: const EdgeInsets.all(16),
                                  child: Row(
                                    children: [
                                      Expanded(
                                        child: Column(
                                          crossAxisAlignment:
                                              CrossAxisAlignment.start,
                                          children: [
                                            Text(
                                              strikeLabels[s.code] ?? s.code,
                                              style: Theme.of(context)
                                                  .textTheme
                                                  .titleSmall
                                                  ?.copyWith(
                                                    fontWeight: FontWeight.w600,
                                                  ),
                                            ),
                                            const SizedBox(height: 2),
                                            Text(
                                              '${idDate(s.createdAt)} · Kedaluwarsa ${idDate(s.expiresAt)}',
                                              style: Theme.of(context)
                                                  .textTheme
                                                  .bodySmall
                                                  ?.copyWith(
                                                    color: AppTokens
                                                        .mutedForeground,
                                                  ),
                                            ),
                                          ],
                                        ),
                                      ),
                                      const SizedBox(width: 8),
                                      s.active
                                          ? const DdkStatusPill.danger('Aktif')
                                          : const DdkStatusPill('Selesai'),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  if (_info != null)
                    Semantics(
                      identifier: 'strike_appeal_done',
                      container: true,
                      child: Padding(
                        padding: const EdgeInsets.only(top: 12),
                        child: DdkNotice(
                          _info!,
                          icon: Icons.check_circle_outline,
                          tone: DdkTone.ok,
                        ),
                      ),
                    ),
                  if (_error != null)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: DdkNotice(
                        _error!,
                        icon: Icons.error_outline,
                        tone: DdkTone.danger,
                      ),
                    ),
                  const SizedBox(height: 8),
                  Semantics(
                    identifier: 'strike_appeal_btn',
                    child: TextButton(
                      onPressed: () =>
                          setState(() => _appealOpen = !_appealOpen),
                      child: const Text('Ajukan banding'),
                    ),
                  ),
                  if (_appealOpen) ...[
                    Semantics(
                      identifier: 'strike_appeal_reason',
                      child: TextField(
                        controller: _reason,
                        maxLength: 1000,
                        maxLines: 3,
                        decoration: const InputDecoration(
                          labelText: 'Alasan banding',
                        ),
                        onChanged: (_) => setState(() {}),
                      ),
                    ),
                    Semantics(
                      identifier: 'strike_appeal_submit',
                      child: FilledButton(
                        onPressed: _reason.text.trim().isEmpty ? null : _appeal,
                        child: const Text('Kirim banding'),
                      ),
                    ),
                  ],
                ],
              ),
            ),
    );
  }
}
