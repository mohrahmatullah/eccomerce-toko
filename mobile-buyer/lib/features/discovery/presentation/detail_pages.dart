import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../cart/presentation/cart_page.dart';
import '../data/discovery_api.dart';
import '../domain/discovery_models.dart';
import 'discovery_widgets.dart';

/// Detail toko: info, produk, ulasan (baca saja). Di luar radius efektif server menjawab 404.
class StoreDetailPage extends ConsumerStatefulWidget {
  const StoreDetailPage({super.key, required this.storeId, required this.spot});
  final String storeId;
  final Spot spot;

  @override
  ConsumerState<StoreDetailPage> createState() => _StoreDetailPageState();
}

class _StoreDetailPageState extends ConsumerState<StoreDetailPage> {
  StoreDetail? _store;
  var _products = const <ProductCard>[];
  var _reviews = const <Review>[];
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final api = ref.read(discoveryApiProvider);
    try {
      final s = await api.store(widget.spot, widget.storeId);
      final p = await api.storeProducts(widget.spot, widget.storeId);
      final r = await api.reviews(widget.storeId);
      if (!mounted) return;
      setState(() {
        _store = s;
        _products = p;
        _reviews = r;
      });
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = _store;
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: Text(s?.card.name ?? 'Toko')),
      body: _error != null
          ? Center(
              child: Semantics(identifier: 'store_error', child: Text(_error!)),
            )
          : s == null
          ? const Center(child: CircularProgressIndicator())
          : Semantics(
              identifier: 'store_detail',
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Semantics(
                    identifier: 'store_open_badge',
                    child: Text(
                      s.card.isOpen ? 'Buka' : 'Tutup',
                      style: t.titleMedium,
                    ),
                  ),
                  Text(
                    '${formatKm(s.card.distanceM)} · layanan ${formatKm(s.radiusM)}',
                  ),
                  Text(
                    'Ongkir ${s.card.fee == 0 ? 'Gratis' : formatRupiah(s.card.fee)}',
                  ),
                  if (s.description != null) Text(s.description!),
                  const SizedBox(height: 12),
                  Text('Produk', style: t.titleMedium),
                  Semantics(
                    identifier: 'store_product_list',
                    child: Column(
                      children: [
                        for (final p in _products)
                          ProductCardTile(product: p, onTap: () {}),
                      ],
                    ),
                  ),
                  const SizedBox(height: 12),
                  Text('Ulasan', style: t.titleMedium),
                  Semantics(
                    identifier: 'store_reviews',
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (_reviews.isEmpty) const Text('Belum ada ulasan.'),
                        for (final r in _reviews)
                          Text('★ ${r.rating} ${r.comment ?? ''}'),
                      ],
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}

/// Detail produk: indikator "Tersisa N"; produk tak tersedia menonaktifkan tombol tambah.
class ProductDetailPage extends ConsumerStatefulWidget {
  const ProductDetailPage({
    super.key,
    required this.productId,
    required this.spot,
  });
  final String productId;
  final Spot spot;

  @override
  ConsumerState<ProductDetailPage> createState() => _ProductDetailPageState();
}

class _ProductDetailPageState extends ConsumerState<ProductDetailPage> {
  ProductDetail? _p;
  String? _error;

  @override
  void initState() {
    super.initState();
    ref
        .read(discoveryApiProvider)
        .product(widget.spot, widget.productId)
        .then((p) {
          if (mounted) setState(() => _p = p);
        })
        .catchError((Object e) {
          if (!mounted) return;
          setState(
            () =>
                _error = e is ApiException ? e.message : 'Gagal memuat produk.',
          );
        });
  }

  Future<void> _add(ProductDetail p) async {
    if (await addToCart(context, ref, p.id, p.minQty) && mounted) {
      await context.push('/cart');
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = _p;
    return Scaffold(
      appBar: AppBar(title: Text(p?.name ?? 'Produk')),
      body: _error != null
          ? Center(child: Text(_error!))
          : p == null
          ? const Center(child: CircularProgressIndicator())
          : Semantics(
              identifier: 'product_detail',
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Text(
                    '${formatRupiah(p.price)} / ${p.unit}',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                  Text(p.storeName),
                  if (p.description != null) Text(p.description!),
                  if (p.stockHint != null)
                    Semantics(
                      identifier: 'product_stock_hint',
                      child: Text(p.stockHint!),
                    ),
                  if (!p.isAvailable) const Text('Produk tidak tersedia.'),
                  const SizedBox(height: 16),
                  Semantics(
                    identifier: 'product_add_to_cart',
                    child: FilledButton(
                      onPressed: p.isAvailable ? () => _add(p) : null,
                      child: const Text('Tambah ke keranjang'),
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
