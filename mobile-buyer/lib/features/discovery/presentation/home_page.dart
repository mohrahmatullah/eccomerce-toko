import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/location/gps_gate_host.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../../auth/presentation/auth_providers.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../data/discovery_api.dart';
import '../data/discovery_cache.dart';
import '../domain/discovery_models.dart';
import 'discovery_map_view.dart';
import 'discovery_widgets.dart';
import 'filter_sheet.dart';

const radiusOptions = [1000, 3000, 5000, 10000];
const radiusKey = 'ddk_discovery_radius';

/// Selang pemeriksaan perpindahan GPS (debounce 5 dtk, BUY-DISC-01); diganti di tes.
final discoveryPollProvider = Provider<Duration>(
  (_) => const Duration(seconds: 5),
);

/// Beranda pembeli: toko dan produk di sekitar, chip radius, pencarian, filter.
class HomePage extends ConsumerStatefulWidget {
  const HomePage({super.key});

  @override
  ConsumerState<HomePage> createState() => _HomePageState();
}

class _HomePageState extends ConsumerState<HomePage> {
  Spot? _spot;
  var _radius = 3000;
  var _filter = const DiscoveryFilter();
  final _q = TextEditingController();
  List<StoreCard> _stores = const [];
  List<ProductCard> _products = const [];
  List<CategoryOption> _categories = const [];
  String? _error;
  var _loading = true;
  var _mapMode = false;
  Timer? _poll;
  var _seq = 0;

  @override
  void initState() {
    super.initState();
    _init();
  }

  Future<void> _init() async {
    // Tampilkan daftar terakhir lebih dulu (offline/koneksi lambat); hasil server menggantikannya.
    final cached = await DiscoveryCache(ref.read(secureStoreProvider)).load();
    if (mounted && cached.isNotEmpty && _stores.isEmpty) {
      setState(() => _stores = cached);
    }
    final saved = int.tryParse(
      await ref.read(secureStoreProvider).read(radiusKey) ?? '',
    );
    if (saved != null && radiusOptions.contains(saved)) _radius = saved;
    await _locate();
    _poll = Timer.periodic(
      ref.read(discoveryPollProvider),
      (_) => _checkMoved(),
    );
  }

  Future<Spot?> _fix() async {
    final f = await ref.read(locationServiceProvider).currentFix();
    return f == null
        ? null
        : Spot(f.lat, f.lng, accuracyM: f.accuracyM, isMock: f.isMock);
  }

  Future<void> _locate() async {
    final s = await _fix();
    if (!mounted) return;
    if (s == null) {
      setState(() {
        _loading = false;
        _error = 'Lokasi belum tersedia. Coba lagi.';
      });
      return;
    }
    _spot = s;
    await _load();
  }

  /// Refresh sekali bila berpindah lebih dari 200 m dari titik terakhir.
  Future<void> _checkMoved() async {
    final prev = _spot;
    final now = await _fix();
    if (!mounted || prev == null || now == null) return;
    if (movedEnough(prev.lat, prev.lng, now.lat, now.lng)) {
      _spot = now;
      await _load();
    }
  }

  Future<void> _load() async {
    final spot = _spot;
    if (spot == null) return;
    final seq = ++_seq;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final api = ref.read(discoveryApiProvider);
      final q = _q.text;
      final stores = await api.stores(
        spot,
        radiusM: _radius,
        q: q,
        filter: _filter,
      );
      final products = await api.products(
        spot,
        radiusM: _radius,
        q: q,
        filter: _filter,
      );
      if (!mounted || seq != _seq) return;
      setState(() {
        _stores = stores;
        _products = products;
      });
      await DiscoveryCache(ref.read(secureStoreProvider)).save(stores);
    } on ApiException catch (e) {
      // Offline dengan daftar cache: tampilkan cache + banner, bukan galat.
      if (mounted && seq == _seq && !(e.isNetwork && _stores.isNotEmpty)) {
        setState(() => _error = e.message);
      }
    } finally {
      if (mounted && seq == _seq) setState(() => _loading = false);
    }
  }

  Future<void> _setRadius(int r) async {
    setState(() => _radius = r);
    await ref.read(secureStoreProvider).write(radiusKey, '$r');
    await _load();
  }

  Future<void> _openFilter() async {
    if (_categories.isEmpty) {
      try {
        _categories = await ref.read(discoveryApiProvider).categories();
      } on ApiException {
        // filter tetap bisa dipakai tanpa daftar kategori
      }
    }
    if (!mounted) return;
    final f = await showFilterSheet(context, _filter, _categories);
    if (f == null) return;
    setState(() => _filter = f);
    await _load();
  }

  @override
  void dispose() {
    _poll?.cancel();
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final user = ref.watch(authControllerProvider).user;
    final t = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: DdkPage(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 24),
            children: [
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Dekat Anda',
                          style: t.bodySmall?.copyWith(
                            color: AppTokens.mutedForeground,
                          ),
                        ),
                        Semantics(
                          identifier: 'home_buyer',
                          child: Text(
                            'Halo, ${user?.fullName ?? ''}',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: t.titleLarge?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Semantics(
                identifier: 'disc_home',
                child: Row(
                  children: [
                    Expanded(
                      child: Semantics(
                        identifier: 'disc_search_input',
                        child: TextField(
                          controller: _q,
                          textInputAction: TextInputAction.search,
                          decoration: const InputDecoration(
                            hintText: 'Cari produk atau toko',
                            prefixIcon: Icon(Icons.search),
                          ),
                          onSubmitted: (_) => _load(),
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Semantics(
                      identifier: 'disc_filter_button',
                      child: IconButton.filledTonal(
                        onPressed: _openFilter,
                        icon: const Icon(Icons.tune),
                        tooltip: 'Filter',
                        style: IconButton.styleFrom(
                          minimumSize: const Size(48, 48),
                          backgroundColor: AppTokens.primarySoft,
                          foregroundColor: AppTokens.primary,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  for (final r in radiusOptions)
                    Semantics(
                      identifier: 'disc_radius_chip_$r',
                      child: ChoiceChip(
                        label: Text('${r ~/ 1000} km'),
                        selected: _radius == r,
                        showCheckmark: false,
                        onSelected: (_) => _setRadius(r),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 4),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  Semantics(
                    identifier: 'discovery_view_toggle_list',
                    child: ChoiceChip(
                      avatar: const Icon(Icons.list, size: 18),
                      label: const Text('Daftar'),
                      selected: !_mapMode,
                      showCheckmark: false,
                      onSelected: (_) => setState(() => _mapMode = false),
                    ),
                  ),
                  Semantics(
                    identifier: 'discovery_view_toggle_map',
                    child: ChoiceChip(
                      avatar: const Icon(Icons.place_outlined, size: 18),
                      label: const Text('Peta'),
                      selected: _mapMode,
                      showCheckmark: false,
                      onSelected: (_) => setState(() => _mapMode = true),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              if (_mapMode && _spot != null)
                DiscoveryMapView(
                  me: LatLng(_spot!.lat, _spot!.lng),
                  radiusM: _radius,
                  pins: pinsFor(_stores, _products),
                  onOpenStore: (id) =>
                      context.push('/stores/$id', extra: _spot),
                  onShowList: () => setState(() => _mapMode = false),
                ),
              if (_loading)
                const Center(
                  child: Padding(
                    padding: EdgeInsets.all(16),
                    child: CircularProgressIndicator(),
                  ),
                ),
              if (_error != null)
                Semantics(
                  identifier: 'disc_error',
                  child: Padding(
                    padding: const EdgeInsets.all(8),
                    child: Text(_error!),
                  ),
                ),
              if (!_loading &&
                  _error == null &&
                  _stores.isEmpty &&
                  _products.isEmpty)
                const DiscoveryEmpty(),
              if (_stores.isNotEmpty) const DdkSectionHeader('Toko di sekitar'),
              Semantics(
                identifier: 'discovery_list',
                container: true,
                child: Column(
                  children: [
                    for (final s in _stores)
                      StoreCardTile(
                        store: s,
                        onTap: () =>
                            context.push('/stores/${s.id}', extra: _spot),
                      ),
                  ],
                ),
              ),
              if (_products.isNotEmpty)
                const Padding(
                  padding: EdgeInsets.only(top: 12),
                  child: DdkSectionHeader('Produk di sekitar'),
                ),
              for (final p in _products)
                ProductCardTile(
                  product: p,
                  onTap: () => context.push('/products/${p.id}', extra: _spot),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
