import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../domain/discovery_models.dart';

/// Kartu toko: nama, jarak, rating, status buka (titik + teks), ongkir, min order. Bayangan lembut tanpa garis.
class StoreCardTile extends StatelessWidget {
  const StoreCardTile({super.key, required this.store, required this.onTap});
  final StoreCard store;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    final muted = t.bodySmall?.copyWith(color: AppTokens.mutedForeground);
    return Semantics(
      identifier: 'disc_store_card_${store.id}',
      child: Card(
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Container(
                  width: 56,
                  height: 56,
                  decoration: BoxDecoration(
                    color: store.isOpen
                        ? AppTokens.primarySoft
                        : AppTokens.border,
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: Icon(
                    Icons.storefront_outlined,
                    color: store.isOpen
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
                        store.name,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: t.titleMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(height: 4),
                      Wrap(
                        spacing: 8,
                        runSpacing: 4,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          store.isOpen
                              ? const DdkStatusPill.ok('Buka')
                              : const DdkStatusPill('Tutup'),
                          Text(formatKm(store.distanceM), style: muted),
                          if (store.rating != null)
                            Text(
                              '★ ${store.rating!.toStringAsFixed(1)}',
                              style: muted,
                            ),
                        ],
                      ),
                      const SizedBox(height: 4),
                      Text(
                        'Ongkir ${store.fee == 0 ? 'Gratis' : formatRupiah(store.fee)}'
                        '${store.minOrder > 0 ? ' · Min ${formatRupiah(store.minOrder)}' : ''}',
                        style: muted,
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class ProductCardTile extends StatelessWidget {
  const ProductCardTile({
    super.key,
    required this.product,
    required this.onTap,
  });
  final ProductCard product;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: 'disc_product_card_${product.id}',
      child: Card(
        child: ListTile(
          onTap: onTap,
          title: Text(product.name),
          subtitle: Text(
            '${formatRupiah(product.price)} / ${product.unit} · ${product.storeName} · ${formatKm(product.distanceM)}'
            '${product.stockHint != null ? ' · ${product.stockHint}' : ''}',
            style: t.bodySmall,
          ),
        ),
      ),
    );
  }
}

/// Keadaan kosong dengan saran memperbesar radius.
class DiscoveryEmpty extends StatelessWidget {
  const DiscoveryEmpty({super.key});

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'disc_empty_state',
    container: true,
    child: const DdkEmptyState(
      icon: Icons.storefront_outlined,
      title: 'Belum ada toko di sekitar Anda',
      message: 'Coba perbesar radius pencarian.',
    ),
  );
}

/// Baris produk di halaman toko: nama, harga per satuan, petunjuk stok; ketuk membuka detail.
class StoreProductTile extends StatelessWidget {
  const StoreProductTile({
    super.key,
    required this.product,
    required this.onTap,
  });
  final ProductCard product;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: 'disc_product_card_${product.id}',
      child: Card(
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                Container(
                  width: 48,
                  height: 48,
                  decoration: BoxDecoration(
                    color: AppTokens.primarySoft,
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: const Icon(
                    Icons.inventory_2_outlined,
                    color: AppTokens.primary,
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        product.name,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: t.titleSmall?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${formatRupiah(product.price)} / ${product.unit}',
                        style: t.bodyMedium?.copyWith(
                          color: AppTokens.primary,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      if (product.stockHint != null) ...[
                        const SizedBox(height: 4),
                        DdkStatusPill.warning(product.stockHint!),
                      ],
                    ],
                  ),
                ),
                const Icon(
                  Icons.chevron_right,
                  color: AppTokens.mutedForeground,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
