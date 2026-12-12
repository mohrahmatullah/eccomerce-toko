import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../../core/location/gps_gate_host.dart';
import '../../../core/map/map_pin_picker.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../cart/data/cart_api.dart';
import '../../cart/domain/cart_models.dart';
import '../../discovery/data/discovery_api.dart';

/// Checkout COD: alamat, quote server, rincian "Siapkan uang pas", pesan. Idempotency-Key dibuat sekali per
/// percobaan (per quote); mengulang tombol Pesan memakai kunci yang sama sehingga tidak ada order ganda.
class CheckoutPage extends ConsumerStatefulWidget {
  const CheckoutPage({super.key});

  @override
  ConsumerState<CheckoutPage> createState() => _CheckoutPageState();
}

class _CheckoutPageState extends ConsumerState<CheckoutPage> {
  List<SavedAddress>? _addresses;
  SavedAddress? _selected;
  Quote? _quote;
  Spot? _spot;
  String? _error;
  String? _key;
  var _confirmed = false;
  var _busy = false;
  final _note = TextEditingController();
  final _name = TextEditingController();
  final _phone = TextEditingController();
  final _text = TextEditingController();
  LatLng? _pin;

  @override
  void initState() {
    super.initState();
    _init();
  }

  @override
  void dispose() {
    _note.dispose();
    _name.dispose();
    _phone.dispose();
    _text.dispose();
    super.dispose();
  }

  Future<Spot?> _fix() async {
    final f = await ref.read(locationServiceProvider).currentFix();
    return f == null
        ? null
        : Spot(f.lat, f.lng, accuracyM: f.accuracyM, isMock: f.isMock);
  }

  Future<void> _init() async {
    try {
      _spot = await _fix();
      final list = await ref.read(cartApiProvider).addresses();
      if (!mounted) return;
      setState(() {
        _addresses = list;
        _selected = list.isEmpty ? null : list.first;
      });
      if (_selected != null) await _requote();
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _requote() async {
    final a = _selected;
    final spot = _spot ?? await _fix();
    if (a == null || spot == null) {
      setState(() => _error = 'Lokasi belum tersedia. Coba lagi.');
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
      _quote = null;
      _confirmed = false;
    });
    try {
      final q = await ref
          .read(cartApiProvider)
          .quote(a.id, spot, confirmPin: false);
      if (!mounted) return;
      setState(() {
        _quote = q;
        _key = const Uuid().v4(); // percobaan baru = kunci baru
      });
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _saveAddress() async {
    final spot = _spot ?? await _fix();
    if (spot == null) {
      setState(() => _error = 'Lokasi belum tersedia. Coba lagi.');
      return;
    }
    setState(() => _busy = true);
    try {
      final pin = _pin;
      final a = await ref
          .read(cartApiProvider)
          .createAddress(
            name: _name.text.trim(),
            phone: _phone.text.trim(),
            text: _text.text.trim(),
            // titik antar = pin di peta (bila digeser); GPS saat ini tetap dikirim terpisah saat quote
            at: pin == null
                ? spot
                : Spot(
                    pin.latitude,
                    pin.longitude,
                    accuracyM: spot.accuracyM,
                    isMock: spot.isMock,
                  ),
          );
      if (!mounted) return;
      setState(() {
        _addresses = [..._addresses ?? const [], a];
        _selected = a;
        _error = null;
      });
      await _requote();
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _place() async {
    final q = _quote;
    final spot = _spot;
    if (q == null || spot == null || _key == null) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final o = await ref
          .read(cartApiProvider)
          .placeOrder(
            quoteId: q.id,
            idempotencyKey: _key!,
            gps: spot,
            note: _note.text,
            confirmPin: _confirmed,
          );
      if (mounted) context.go('/orders/pending', extra: o);
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() => _error = e.message);
      // Harga/stok berubah atau quote habis: hitung ulang agar pembeli melihat angka terbaru.
      if (const {
        'PRICE_CHANGED',
        'QUOTE_EXPIRED',
        'INSUFFICIENT_STOCK',
      }.contains(e.code)) {
        await _requote();
        if (mounted) setState(() => _error = e.message);
      }
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final list = _addresses;
    final q = _quote;
    return Scaffold(
      appBar: AppBar(title: const Text('Checkout')),
      body: list == null
          ? (_error != null
                ? DdkErrorState(message: _error!)
                : const DdkLoadingList(count: 3, height: 96))
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                if (list.isEmpty) _addressForm() else _picker(list),
                if (q != null) ..._summary(q),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Semantics(
                      identifier: 'chk_eligibility_error',
                      container: true,
                      child: DdkNotice(
                        _error!,
                        icon: Icons.error_outline,
                        tone: DdkTone.danger,
                      ),
                    ),
                  ),
              ],
            ),
    );
  }

  Widget _picker(List<SavedAddress> list) => Semantics(
    identifier: 'chk_address_picker',
    child: DropdownButtonFormField<String>(
      initialValue: _selected?.id,
      decoration: const InputDecoration(labelText: 'Alamat antar'),
      items: [
        for (final a in list)
          DropdownMenuItem(
            value: a.id,
            child: Text(
              '${a.label} · ${a.addressText}',
              overflow: TextOverflow.ellipsis,
            ),
          ),
      ],
      onChanged: _busy
          ? null
          : (id) {
              setState(() => _selected = list.firstWhere((a) => a.id == id));
              _requote();
            },
    ),
  );

  Widget _addressForm() => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text('Alamat antar', style: Theme.of(context).textTheme.titleMedium),
      Semantics(
        identifier: 'chk_addr_name',
        child: TextField(
          controller: _name,
          decoration: const InputDecoration(labelText: 'Nama penerima'),
        ),
      ),
      Semantics(
        identifier: 'chk_addr_phone',
        child: TextField(
          controller: _phone,
          keyboardType: TextInputType.phone,
          decoration: const InputDecoration(labelText: 'Nomor telepon (+62…)'),
        ),
      ),
      Semantics(
        identifier: 'chk_addr_text',
        child: TextField(
          controller: _text,
          decoration: const InputDecoration(labelText: 'Alamat lengkap'),
        ),
      ),
      const SizedBox(height: 8),
      if (_spot != null)
        MapPinPicker(
          semanticsId: 'address_map_picker',
          label: 'Pilih titik antar di peta',
          initial: LatLng(_spot!.lat, _spot!.lng),
          onChanged: (p) => _pin = p,
          onUseMyLocation: () async {
            final f = await _fix();
            if (f == null || f.isMock) {
              if (mounted) {
                setState(() => _error = 'Lokasi belum tersedia. Coba lagi.');
              }
              return null;
            }
            return LatLng(f.lat, f.lng);
          },
          useMyLocationId: 'address_use_my_location',
        ),
      const SizedBox(height: 8),
      Semantics(
        identifier: 'chk_addr_save',
        child: FilledButton(
          onPressed: _busy ? null : _saveAddress,
          child: const Text('Simpan alamat'),
        ),
      ),
    ],
  );

  List<Widget> _summary(Quote q) => [
    const SizedBox(height: 16),
    Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Semantics(
          identifier: 'chk_total',
          child: Text(
            'Total ${rupiah(q.total)} (barang ${rupiah(q.subtotal)} + ongkir ${rupiah(q.deliveryFee)})',
            style: Theme.of(context).textTheme.titleMedium
                ?.copyWith(fontWeight: FontWeight.w700),
          ),
        ),
      ),
    ),
    const SizedBox(height: 12),
    Semantics(
      identifier: 'chk_cod_hint',
      container: true,
      child: DdkNotice(
        'Siapkan uang pas ${rupiah(q.total)}\n'
        'Bayar tunai saat barang tiba dan sudah Anda periksa. PIN serah-terima '
        'hanya diberikan setelah barang diperiksa dan dibayar.',
        icon: Icons.payments_outlined,
      ),
    ),
    const SizedBox(height: 12),
    Semantics(
      identifier: 'cod_safety_text',
      child: Row(
        children: [
          const Icon(
            Icons.shield_outlined,
            size: 18,
            color: AppTokens.mutedForeground,
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              'Bertemu penjual di tempat ramai bila memungkinkan',
              style: Theme.of(context).textTheme.bodySmall
                  ?.copyWith(color: AppTokens.mutedForeground),
            ),
          ),
        ],
      ),
    ),
    if (q.codBlockedUntil != null)
      Semantics(
        identifier: 'cod_blocked_banner',
        container: true,
        child: Padding(
          padding: const EdgeInsets.only(top: 12),
          child: DdkNotice(
            'COD Anda diblokir sampai ${idDate(q.codBlockedUntil!)}',
            icon: Icons.block_outlined,
            tone: DdkTone.danger,
          ),
        ),
      ),
    if (!q.eligible)
      for (final r in q.reasons.where(
        (r) => !(r == 'COD_BLOCKED' && q.codBlockedUntil != null),
      ))
        Semantics(
          identifier: 'chk_eligibility_error',
          container: true,
          child: Padding(
            padding: const EdgeInsets.only(top: 12),
            child: DdkNotice(
              eligibilityTexts[r] ?? 'Pesanan belum dapat dibuat.',
              icon: Icons.error_outline,
              tone: DdkTone.danger,
            ),
          ),
        ),
    if (q.mismatch)
      Semantics(
        identifier: 'chk_pin_map',
        child: CheckboxListTile(
          value: _confirmed,
          onChanged: (v) => setState(() => _confirmed = v ?? false),
          title: const Text(
            'Lokasi Anda berbeda dari alamat. Titik antar sudah benar.',
          ),
        ),
      ),
    const SizedBox(height: 12),
    Semantics(
      identifier: 'chk_note',
      child: TextField(
        controller: _note,
        maxLength: 200,
        decoration: const InputDecoration(labelText: 'Catatan untuk penjual'),
      ),
    ),
    const SizedBox(height: 8),
    Semantics(
      identifier: 'chk_place_order',
      child: FilledButton(
        style: FilledButton.styleFrom(
          backgroundColor: AppTokens.accent,
          foregroundColor: AppTokens.onAccent,
          minimumSize: const Size.fromHeight(52),
        ),
        onPressed: q.eligible && (!q.mismatch || _confirmed) && !_busy
            ? _place
            : null,
        child: const Text('Pesan'),
      ),
    ),
  ];
}
