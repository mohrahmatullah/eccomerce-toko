import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../../onboarding/data/store_api.dart';
import '../../onboarding/domain/rules.dart';

/// Status toko: menunggu tinjauan, ditolak (alasan), ditangguhkan, atau aktif.
class StorePage extends ConsumerStatefulWidget {
  const StorePage({super.key});

  @override
  ConsumerState<StorePage> createState() => _StorePageState();
}

class _StorePageState extends ConsumerState<StorePage> {
  MyStore? _store;
  String? _error;
  var _loading = true;
  var _busy = false;
  String? _notice;
  final _radius = TextEditingController();
  final _lat = TextEditingController();
  final _lng = TextEditingController();

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final s = await ref.read(storeApiProvider).myStore();
      if (!mounted) return;
      if (s == null) {
        context.go('/onboarding');
        return;
      }
      setState(() {
        _store = s;
        _radius.text = '${s.radiusM}';
      });
    } on ApiException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  void dispose() {
    _radius.dispose();
    _lat.dispose();
    _lng.dispose();
    super.dispose();
  }

  Future<void> _run(Future<void> Function(StoreApi) action, String done) async {
    setState(() {
      _busy = true;
      _error = null;
      _notice = null;
    });
    try {
      await action(ref.read(storeApiProvider));
      _notice = done;
      await _load();
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _saveRadius() {
    final r = int.tryParse(_radius.text);
    if (r == null || r <= 0) {
      setState(() => _error = 'Radius harus bilangan bulat.');
      return;
    }
    _run((api) => api.setRadius(r), 'Radius disimpan.');
  }

  void _requestLocation() {
    final p = parsePoint(_lat.text, _lng.text);
    if (p == null) {
      setState(() => _error = 'Isi lintang dan bujur yang valid.');
      return;
    }
    _run(
      (api) => api.requestLocation(p.lat, p.lng),
      'Permintaan lokasi dikirim.',
    );
  }

  String _label(String status) => switch (status) {
    'PENDING_REVIEW' => 'Menunggu verifikasi',
    'ACTIVE' => 'Aktif',
    'REJECTED' => 'Ditolak',
    'SUSPENDED' => 'Ditangguhkan',
    _ => status,
  };

  String _statusId(String status) => switch (status) {
    'PENDING_REVIEW' => 'review_status_pending',
    'ACTIVE' => 'review_status_active',
    'REJECTED' => 'review_status_rejected',
    _ => 'review_status_suspended',
  };

  @override
  Widget build(BuildContext context) {
    final s = _store;
    return AuthScaffold(
      title: 'Toko saya',
      children: [
        if (_loading) const Center(child: CircularProgressIndicator()),
        AuthErrorText(_error),
        if (s != null) ...[
          Semantics(
            identifier: 'store_name',
            child: Text(s.name, style: Theme.of(context).textTheme.titleMedium),
          ),
          const SizedBox(height: 8),
          Semantics(
            identifier: _statusId(s.status),
            child: Text('● ${_label(s.status)}'),
          ),
          if (s.statusReason != null)
            Semantics(
              identifier: 'store_reason',
              child: Text('Alasan: ${s.statusReason}'),
            ),
          if (s.status == 'ACTIVE' && s.offline)
            Semantics(
              identifier: 'store_offline',
              child: const Text(
                'Toko terlihat offline. Buka aplikasi agar pesanan masuk.',
              ),
            ),
          if (s.locationPending)
            Semantics(
              identifier: 'store_location_pending',
              child: const Text('Perubahan lokasi menunggu persetujuan.'),
            ),
        ],
        if (_notice != null)
          Semantics(identifier: 'store_notice', child: Text(_notice!)),
        if (s != null && s.autoClosed)
          Semantics(
            identifier: 'store_auto_closed',
            child: const Text(
              'Toko ditutup otomatis karena pesanan tidak direspons. Buka kembali bila siap.',
            ),
          ),
        if (s != null && s.status == 'REJECTED')
          AuthLinkButton(
            id: 'store_resubmit_button',
            label: 'Perbaiki dan kirim ulang',
            onPressed: () => context.go('/onboarding'),
          ),
        if (s != null && s.status == 'ACTIVE') ...[
          const SizedBox(height: 8),
          Semantics(
            identifier: 'store_open_state',
            child: Text(
              s.openEffective ? 'Toko sedang buka.' : 'Toko sedang tutup.',
            ),
          ),
          AuthLinkButton(
            id: 'store_toggle_open_button',
            label: s.openManual ? 'Tutup toko' : 'Buka toko',
            onPressed: _busy
                ? null
                : () => _run(
                    (api) => api.setOpen(!s.openManual),
                    'Status buka diperbarui.',
                  ),
          ),
          AuthTextField(
            id: 'store_radius_input',
            label: 'Radius antar (meter)',
            controller: _radius,
            keyboard: TextInputType.number,
          ),
          AuthLinkButton(
            id: 'store_radius_save_button',
            label: 'Simpan radius',
            onPressed: _busy ? null : _saveRadius,
          ),
          if (!s.locationPending) ...[
            AuthTextField(
              id: 'store_lat_input',
              label: 'Lintang baru',
              controller: _lat,
              keyboard: const TextInputType.numberWithOptions(
                decimal: true,
                signed: true,
              ),
            ),
            AuthTextField(
              id: 'store_lng_input',
              label: 'Bujur baru',
              controller: _lng,
              keyboard: const TextInputType.numberWithOptions(
                decimal: true,
                signed: true,
              ),
            ),
            AuthLinkButton(
              id: 'store_location_submit_button',
              label: 'Ajukan lokasi baru',
              onPressed: _busy ? null : _requestLocation,
            ),
          ],
        ],
        AuthLinkButton(
          id: 'store_back_button',
          label: 'Kembali',
          onPressed: () => context.go('/'),
        ),
      ],
    );
  }
}
