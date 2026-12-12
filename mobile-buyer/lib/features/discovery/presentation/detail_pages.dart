import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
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
    setState(() => _error = null);
    try {
      final s = await api.store(widget.spot, widget.storeId);
      final p = await api.storeProducts(widget.spot, widget.storeId);
      // Ulasan pelengkap: gagal memuatnya tidak boleh menghalangi toko dan produk.
      var r = const <Review>[];
      try {
        r = await api.reviews(widget.storeId);
      } catch (_) {}
      if (!mounted) return;
      setState(() {
        _store = s;
        _products = p;
        _reviews = r;
      });
    } catch (e) {
      if (mounted) {
        setState(
          () => _error = e is ApiException
              ? e.message
              : 'Toko belum dapat dimuat. Periksa koneksi Anda.',
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = _store;
    return Scaffold(
      appBar: AppBar(title: Text(s?.card.name ?? 'Toko')),
      body: _error != null
          ? Semantics(
              identifier: 'store_error',
              container: true,
              child: DdkErrorState(message: _error!, onRetry: _load),
            )
          : s == null
          ? const DdkLoadingList(count: 3, height: 120)
          : RefreshIndicator(
              onRefresh: _load,
              child: Semantics(
                identifier: 'store_detail',
                child: ListView(
                  padding: const EdgeInsets.all(16),
                  children: [
                    _StoreHeader(store: s),
                    if (!s.card.isOpen) ...[
                      const SizedBox(height: 12),
                      Semantics(
                        identifier: 'store_closed_notice',
                        container: true,
                        child: const DdkNotice(
                          'Toko sedang tutup. Produk tetap bisa dilihat, '
                          'tetapi pesanan baru belum dapat dibuat.',
                          icon: Icons.schedule_outlined,
                        ),
                      ),
                    ],
                    DdkSectionHeader('Produk (${_products.length})'),
                    Semantics(
                      identifier: 'store_product_list',
                      container: true,
                      child: _products.isEmpty
                          ? const DdkEmptyState(
                              icon: Icons.inventory_2_outlined,
                              title: 'Toko ini belum punya produk',
                              message: 'Coba lihat toko lain di sekitar Anda.',
                            )
                          : Column(
                              children: [
                                for (final p in _products)
                                  StoreProductTile(
                                    product: p,
                                    onTap: () => context.push(
                                      '/products/${p.id}',
                                      extra: widget.spot,
                                    ),
                                  ),
                              ],
                            ),
                    ),
                    const DdkSectionHeader('Ulasan'),
                    Semantics(
                      identifier: 'store_reviews',
                      container: true,
                      child: _reviews.isEmpty
                          ? Text(
                              'Belum ada ulasan.',
                              style: Theme.of(context).textTheme.bodyMedium
                                  ?.copyWith(color: AppTokens.mutedForeground),
                            )
                          : Column(
                              children: [
                                for (final r in _reviews) _ReviewCard(r),
                              ],
                            ),
                    ),
                  ],
                ),
              ),
            ),
    );
  }
}

class _StoreHeader extends StatelessWidget {
  const _StoreHeader({required this.store});
  final StoreDetail store;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    final muted = t.bodyMedium?.copyWith(color: AppTokens.mutedForeground);
    final c = store.card;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Container(
                  width: 56,
                  height: 56,
                  decoration: BoxDecoration(
                    color: c.isOpen ? AppTokens.primarySoft : AppTokens.border,
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: Icon(
                    Icons.storefront_outlined,
                    color: c.isOpen
                        ? AppTokens.primary
                        : AppTokens.mutedForeground,
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        c.name,
                        style: t.titleLarge?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      const SizedBox(height: 4),
                      Semantics(
                        identifier: 'store_open_badge',
                        container: true,
                        child: c.isOpen
                            ? const DdkStatusPill.ok('Buka')
                            : const DdkStatusPill('Tutup'),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 16,
              runSpacing: 4,
              children: [
                Text(formatKm(c.distanceM), style: muted),
                Text('layanan ${formatKm(store.radiusM)}', style: muted),
                if (c.rating != null)
                  Text(
                    '★ ${c.rating!.toStringAsFixed(1)} (${c.ratingCount})',
                    style: muted,
                  ),
              ],
            ),
            const SizedBox(height: 4),
            Text(
              'Ongkir ${c.fee == 0 ? 'Gratis' : formatRupiah(c.fee)}'
              '${c.minOrder > 0 ? ' · Min ${formatRupiah(c.minOrder)}' : ''}',
              style: muted,
            ),
            if (store.description != null &&
                store.description!.trim().isNotEmpty) ...[
              const SizedBox(height: 12),
              Text(store.description!, style: t.bodyMedium),
            ],
          ],
        ),
      ),
    );
  }
}

class _ReviewCard extends StatelessWidget {
  const _ReviewCard(this.review);
  final Review review;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '★ ${review.rating}',
              style: t.titleSmall?.copyWith(fontWeight: FontWeight.w700),
            ),
            if (review.comment != null && review.comment!.isNotEmpty) ...[
              const SizedBox(height: 4),
              Text(review.comment!, style: t.bodyMedium),
            ],
          ],
        ),
      ),
    );
  }
}

/// Detail produk: indikator "Tersisa N"; produk tak tersedia atau toko tutup menonaktifkan tombol tambah.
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
    _load();
  }

  Future<void> _load() async {
    setState(() => _error = null);
    try {
      final p = await ref
          .read(discoveryApiProvider)
          .product(widget.spot, widget.productId);
      if (mounted) setState(() => _p = p);
    } catch (e) {
      if (mounted) {
        setState(
          () => _error = e is ApiException ? e.message : 'Gagal memuat produk.',
        );
      }
    }
  }

  Future<void> _add(ProductDetail p) async {
    if (await addToCart(context, ref, p.id, p.minQty) && mounted) {
      await context.push('/cart');
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = _p;
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: Text(p?.name ?? 'Produk')),
      body: _error != null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : p == null
          ? const DdkLoadingList(count: 2, height: 140)
          : Semantics(
              identifier: 'product_detail',
              child: Column(
                children: [
                  Expanded(
                    child: ListView(
                      padding: const EdgeInsets.all(16),
                      children: [
                        Card(
                          child: Padding(
                            padding: const EdgeInsets.all(16),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  p.name,
                                  style: t.titleLarge?.copyWith(
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                                const SizedBox(height: 4),
                                Text(
                                  '${formatRupiah(p.price)} / ${p.unit}',
                                  style: t.titleLarge?.copyWith(
                                    color: AppTokens.primary,
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                                const SizedBox(height: 12),
                                Row(
                                  children: [
                                    const Icon(
                                      Icons.storefront_outlined,
                                      size: 18,
                                      color: AppTokens.mutedForeground,
                                    ),
                                    const SizedBox(width: 6),
                                    Expanded(
                                      child: Text(
                                        p.storeName,
                                        style: t.bodyMedium?.copyWith(
                                          color: AppTokens.mutedForeground,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                                if (p.stockHint != null) ...[
                                  const SizedBox(height: 12),
                                  Semantics(
                                    identifier: 'product_stock_hint',
                                    container: true,
                                    child: DdkStatusPill.warning(p.stockHint!),
                                  ),
                                ],
                              ],
                            ),
                          ),
                        ),
                        if (p.description != null &&
                            p.description!.trim().isNotEmpty) ...[
                          const DdkSectionHeader('Deskripsi'),
                          Text(p.description!, style: t.bodyMedium),
                        ],
                        if (!p.isAvailable) ...[
                          const SizedBox(height: 12),
                          const DdkNotice(
                            'Produk tidak tersedia.',
                            icon: Icons.block_outlined,
                            tone: DdkTone.danger,
                          ),
                        ] else if (!p.storeOpen) ...[
                          const SizedBox(height: 12),
                          const DdkNotice(
                            'Toko sedang tutup, produk belum bisa dipesan.',
                            icon: Icons.schedule_outlined,
                          ),
                        ],
                      ],
                    ),
                  ),
                  SafeArea(
                    top: false,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(16, 8, 16, 12),
                      child: Semantics(
                        identifier: 'product_add_to_cart',
                        child: FilledButton(
                          style: FilledButton.styleFrom(
                            backgroundColor: AppTokens.accent,
                            foregroundColor: AppTokens.onAccent,
                            minimumSize: const Size.fromHeight(52),
                          ),
                          onPressed: p.isAvailable && p.storeOpen
                              ? () => _add(p)
                              : null,
                          child: const Text('Tambah ke keranjang'),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
