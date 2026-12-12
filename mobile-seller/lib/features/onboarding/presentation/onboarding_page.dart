import '../../../core/platform/secure_screen.dart';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/location/gps_gate_host.dart';
import '../../../core/map/map_pin_picker.dart';
import '../../../core/network/error_mapper.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../data/image_file_picker.dart';
import '../data/store_api.dart';
import '../domain/rules.dart';

final filePickerProvider = Provider<FilePicker>((_) => ImageFilePicker());

const _stepTitles = [
  'Profil toko',
  'Lokasi dan radius',
  'Dokumen KYC',
  'Tinjau dan kirim',
];

/// Wizard pendaftaran toko 4 langkah. Draft (tanpa NIK dan berkas) disimpan tiap pindah langkah.
class OnboardingPage extends ConsumerStatefulWidget {
  const OnboardingPage({super.key});

  @override
  ConsumerState<OnboardingPage> createState() => _OnboardingPageState();
}

class _OnboardingPageState extends ConsumerState<OnboardingPage> {
  final _name = TextEditingController();
  final _desc = TextEditingController();
  final _address = TextEditingController();
  final _lat = TextEditingController();
  final _lng = TextEditingController();
  final _radius = TextEditingController(text: '1500');
  final _nik = TextEditingController();
  final _files = <String, KycFile>{};
  var _step = 1;
  var _accept = false;
  var _busy = false;
  String? _error;
  LatLng? _center;

  final _secure = const SecureScreen();

  @override
  void initState() {
    super.initState();
    _secure
        .enable(); // KTP, selfie, dan NIK tidak boleh tertangkap layar (SEC-40)
    _radius.addListener(() => setState(() {}));
    _resume().then((_) => _initCenter());
  }

  @override
  void dispose() {
    _secure.disable();
    for (final c in [_name, _desc, _address, _lat, _lng, _radius, _nik]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _resume() async {
    try {
      final d = await ref.read(storeApiProvider).draft();
      if (d == null || !mounted) {
        return;
      }
      setState(() {
        _name.text = '${d.data['name'] ?? ''}';
        _desc.text = '${d.data['description'] ?? ''}';
        _address.text = '${d.data['address_text'] ?? ''}';
        _lat.text = '${d.data['lat'] ?? ''}';
        _lng.text = '${d.data['lng'] ?? ''}';
        _radius.text = '${d.data['radius'] ?? '1500'}';
        _step = d.step.clamp(1, 3);
      });
    } on ApiException {
      // tanpa draft: mulai dari langkah 1
    }
  }

  /// Pusat peta awal: titik draft, atau GPS asli bila ada, atau Jakarta. Pin baru dianggap dipilih
  /// hanya setelah digeser atau memakai "Gunakan lokasi saya" (lat/lng tetap kosong sebelum itu).
  Future<void> _initCenter() async {
    var c = parsePoint(_lat.text, _lng.text);
    LatLng? at = c == null ? null : LatLng(c.lat, c.lng);
    if (at == null) {
      try {
        final f = await ref.read(locationServiceProvider).currentFix();
        if (f != null && !f.isMock) at = LatLng(f.lat, f.lng);
      } catch (_) {
        // tanpa GPS: peta tetap bisa digeser dari titik bawaan
      }
    }
    if (mounted) setState(() => _center = at ?? const LatLng(-6.2, 106.8166));
  }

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

  void _pin(LatLng p) {
    _lat.text = p.latitude.toStringAsFixed(6);
    _lng.text = p.longitude.toStringAsFixed(6);
    setState(() {});
  }

  String? _validate() {
    switch (_step) {
      case 1:
        if (!validStoreName(_name.text)) {
          return 'Nama toko 3 sampai 60 karakter.';
        }
        if (_address.text.trim().isEmpty) return 'Alamat wajib diisi.';
      case 2:
        if (parsePoint(_lat.text, _lng.text) == null) {
          return 'Geser pin ke titik toko atau gunakan lokasi saya.';
        }
        if ((int.tryParse(_radius.text) ?? 0) <= 0) {
          return 'Radius harus bilangan bulat.';
        }
      case 3:
        if (!validNik(_nik.text)) return 'NIK tidak valid (16 digit).';
        if (!(_files.containsKey('KTP') &&
            _files.containsKey('SELFIE') &&
            _files.containsKey('STORE'))) {
          return 'Lengkapi semua dokumen KYC.';
        }
      case 4:
        if (!_accept) return 'Setujui syarat kemitraan untuk melanjutkan.';
    }
    return null;
  }

  Map<String, dynamic> _draftData() => {
    'name': _name.text,
    'description': _desc.text,
    'address_text': _address.text,
    'lat': _lat.text,
    'lng': _lng.text,
    'radius': _radius.text,
  };

  Future<void> _next() async {
    final problem = _validate();
    if (problem != null) {
      setState(() => _error = problem);
      return;
    }
    setState(() {
      _error = null;
      _busy = true;
    });
    final api = ref.read(storeApiProvider);
    try {
      if (_step < 4) {
        await api.saveDraft(_step + 1, _draftData());
        setState(() => _step += 1);
      } else {
        await _submit(api);
      }
    } on ApiException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _submit(StoreApi api) async {
    final ktp = await api.upload(_files['KTP']!, 'KTP');
    final selfie = await api.upload(_files['SELFIE']!, 'SELFIE');
    final front = await api.upload(_files['STORE']!, 'STORE');
    final p = parsePoint(_lat.text, _lng.text)!;
    await api.submit({
      'name': _name.text.trim(),
      'description': _desc.text,
      'address_text': _address.text.trim(),
      'location': {'lat': p.lat, 'lng': p.lng},
      'radius_m': int.parse(_radius.text),
      'ktp_nik': _nik.text,
      'media': {'ktp': ktp, 'selfie_ktp': selfie, 'store_front': front},
      'accept_partner_terms': _accept,
    });
    if (mounted) context.go('/store');
  }

  Future<void> _pick(String purpose) async {
    final f = await ref.read(filePickerProvider).pick();
    if (f != null) setState(() => _files[purpose] = f);
  }

  Widget _docButton(String purpose, String label, String id) {
    final done = _files.containsKey(purpose);
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Semantics(
        identifier: id,
        child: OutlinedButton(
          onPressed: () => _pick(purpose),
          child: Text(done ? '$label ✓' : label),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return AuthScaffold(
      title: 'Daftar toko',
      subtitle: 'Langkah $_step dari 4: ${_stepTitles[_step - 1]}',
      children: [
        Semantics(
          identifier: 'reg_progress',
          container: true,
          child: AuthStepBadge(_step, 4),
        ),
        const SizedBox(height: 8),
        LinearProgressIndicator(
          value: _step / 4,
          minHeight: 6,
          borderRadius: BorderRadius.circular(3),
        ),
        const SizedBox(height: 16),
        if (_step == 1) ...[
          AuthTextField(
            id: 'reg_name_input',
            label: 'Nama toko',
            controller: _name,
          ),
          AuthTextField(
            id: 'reg_desc_input',
            label: 'Deskripsi',
            controller: _desc,
          ),
          AuthTextField(
            id: 'reg_address_input',
            label: 'Alamat',
            controller: _address,
          ),
        ] else if (_step == 2) ...[
          if (_center == null)
            const Center(child: CircularProgressIndicator())
          else
            MapPinPicker(
              semanticsId: 'store_map_picker',
              label: 'Pilih titik toko di peta',
              initial: _center!,
              radiusM: (int.tryParse(_radius.text) ?? 0).toDouble(),
              onChanged: _pin,
              onUseMyLocation: _myLocation,
              useMyLocationId: 'store_use_my_location',
            ),
          AuthTextField(
            id: 'reg_radius_input',
            label: 'Radius antar (meter)',
            controller: _radius,
            keyboard: TextInputType.number,
          ),
        ] else if (_step == 3) ...[
          AuthTextField(
            id: 'reg_nik_input',
            label: 'NIK pemilik',
            controller: _nik,
            keyboard: TextInputType.number,
          ),
          _docButton('KTP', 'Foto KTP', 'reg_ktp_button'),
          _docButton('SELFIE', 'Selfie dengan KTP', 'reg_selfie_button'),
          _docButton('STORE', 'Foto depan toko', 'reg_front_button'),
        ] else ...[
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('Nama: ${_name.text}'),
                  const SizedBox(height: 4),
                  Text('Alamat: ${_address.text}'),
                  const SizedBox(height: 4),
                  Text('Radius: ${_radius.text} m'),
                  const SizedBox(height: 4),
                  Text(
                    'NIK: •••• •••• •••• ${_nik.text.substring(_nik.text.length - 4)}',
                  ),
                ],
              ),
            ),
          ),
          Semantics(
            identifier: 'reg_accept_checkbox',
            child: CheckboxListTile(
              value: _accept,
              onChanged: (v) => setState(() => _accept = v ?? false),
              title: const Text('Saya menyetujui syarat kemitraan.'),
              controlAffinity: ListTileControlAffinity.leading,
            ),
          ),
        ],
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'reg_next_button',
          label: _step == 4 ? 'Kirim pendaftaran' : 'Lanjut',
          loading: _busy,
          onPressed: _next,
        ),
        if (_step > 1)
          AuthLinkButton(
            id: 'reg_back_button',
            label: 'Kembali',
            onPressed: _busy ? null : () => setState(() => _step -= 1),
          ),
      ],
    );
  }
}
