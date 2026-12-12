import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/widgets/ddk_layout.dart';
import '../../../core/location/gps_gate_host.dart';
import '../../../core/map/map_pin_picker.dart';
import '../../../core/network/error_mapper.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../../onboarding/data/store_api.dart';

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
  LatLng? _picked;

  @override
  void initState() {
    super.initState();
    _radius.addListener(() => setState(() {}));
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
    final p = _picked;
    if (p == null) {
      setState(() => _error = 'Geser pin ke titik toko yang baru.');
      return;
    }
    _run(
      (api) => api.requestLocation(p.latitude, p.longitude),
      'Permintaan lokasi dikirim.',
    );
  }

  /// "Gunakan lokasi saya": hanya GPS asli; lokasi palsu ditolak (SEL-AUTH-01).
  Future<LatLng?> _myLocation() async {
    final f = await ref.read(locationServiceProvider).currentFix();
    if (f == null) {
      if (mounted) setState(() => _error = 'Lokasi belum tersedia. Coba lagi.');
      return null;
    }
    if (f.isMock) {
      if (mounted) {
        setState(
          () => _error = 'Lokasi palsu terdeteksi. Matikan lokasi palsu.',
        );
      }
      return null;
    }
    return LatLng(f.lat, f.lng);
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
            child: Text(
              s.name,
              style: Theme.of(context).textTheme.titleLarge
                  ?.copyWith(fontWeight: FontWeight.w700),
            ),
          ),
          const SizedBox(height: 8),
          Semantics(
            identifier: _statusId(s.status),
            child: Align(
              alignment: Alignment.centerLeft,
              child: DdkStatusPill(
                _label(s.status),
                tone: switch (s.status) {
                  'ACTIVE' => DdkTone.ok,
                  'PENDING_REVIEW' => DdkTone.warning,
                  'REJECTED' || 'SUSPENDED' => DdkTone.danger,
                  _ => DdkTone.neutral,
                },
              ),
            ),
          ),
          if (s.statusReason != null)
            Semantics(
              identifier: 'store_reason',
              container: true,
              child: Padding(
                padding: const EdgeInsets.only(top: 8),
                child: DdkNotice(
                  'Alasan: ${s.statusReason}',
                  icon: Icons.info_outline,
                  tone: DdkTone.danger,
                ),
              ),
            ),
          if (s.status == 'ACTIVE' && s.offline)
            Semantics(
              identifier: 'store_offline',
              container: true,
              child: Padding(
                padding: const EdgeInsets.only(top: 8),
                child: DdkNotice(
                  'Toko terlihat offline. Buka aplikasi agar pesanan masuk.',
                  icon: Icons.cloud_off_outlined,
                  tone: DdkTone.warning,
                ),
              ),
            ),
          if (s.locationPending)
            Semantics(
              identifier: 'store_location_pending',
              container: true,
              child: Padding(
                padding: const EdgeInsets.only(top: 8),
                child: DdkNotice(
                  'Perubahan lokasi menunggu persetujuan.',
                  icon: Icons.schedule_outlined,
                  tone: DdkTone.warning,
                ),
              ),
            ),
        ],
        if (_notice != null)
          Semantics(
            identifier: 'store_notice',
            container: true,
            child: Padding(
              padding: const EdgeInsets.only(top: 8),
              child: DdkNotice(
                _notice!,
                icon: Icons.check_circle_outline,
                tone: DdkTone.ok,
              ),
            ),
          ),
        if (s != null && s.autoClosed)
          Semantics(
            identifier: 'store_auto_closed',
            container: true,
            child: const Padding(
              padding: EdgeInsets.only(top: 8),
              child: DdkNotice(
                'Toko ditutup otomatis karena pesanan tidak direspons. Buka kembali bila siap.',
                icon: Icons.schedule_outlined,
              ),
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
            container: true,
            child: Align(
              alignment: Alignment.centerLeft,
              child: s.openEffective
                  ? const DdkStatusPill.ok('Toko sedang buka.')
                  : const DdkStatusPill('Toko sedang tutup.'),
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
          if (s.lat != null && s.lng != null)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 8),
              child: MapPinPicker(
                semanticsId: 'store_map_picker',
                label: 'Peta lokasi dan radius toko',
                initial: LatLng(s.lat!, s.lng!),
                radiusM: (int.tryParse(_radius.text) ?? s.radiusM).toDouble(),
                onChanged: (p) => _picked = p,
                onUseMyLocation: _myLocation,
                useMyLocationId: 'store_use_my_location',
              ),
            ),
          if (!s.locationPending)
            AuthLinkButton(
              id: 'store_location_submit_button',
              label: 'Ajukan lokasi baru',
              onPressed: _busy ? null : _requestLocation,
            ),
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
