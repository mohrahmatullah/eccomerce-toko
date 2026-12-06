import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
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
          ? Center(child: Text(_error!))
          : d == null
          ? const Center(child: CircularProgressIndicator())
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                if (d.warning)
                  Semantics(
                    identifier: 'strikes_warning_banner',
                    child: Container(
                      padding: const EdgeInsets.all(12),
                      margin: const EdgeInsets.only(bottom: 12),
                      decoration: BoxDecoration(
                        color: Theme.of(context).colorScheme.errorContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: const Text(
                        'Satu strike lagi menangguhkan toko Anda',
                      ),
                    ),
                  ),
                if (d.items.isEmpty)
                  Semantics(
                    identifier: 'strikes_empty_text',
                    child: const Text('Belum ada strike'),
                  )
                else
                  Semantics(
                    identifier: 'strikes_list',
                    child: Column(
                      children: [
                        for (final s in d.items)
                          Semantics(
                            identifier: 'strike_item_${s.id}',
                            child: ListTile(
                              title: Text(strikeLabels[s.code] ?? s.code),
                              subtitle: Text(
                                '${idDate(s.createdAt)} · Kedaluwarsa ${idDate(s.expiresAt)}',
                              ),
                              trailing: Text(s.active ? 'Aktif' : 'Selesai'),
                            ),
                          ),
                      ],
                    ),
                  ),
                if (_info != null)
                  Semantics(
                    identifier: 'strike_appeal_done',
                    child: Text(_info!),
                  ),
                if (_error != null) Text(_error!),
                Semantics(
                  identifier: 'strike_appeal_btn',
                  child: TextButton(
                    onPressed: () => setState(() => _appealOpen = !_appealOpen),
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
    );
  }
}
