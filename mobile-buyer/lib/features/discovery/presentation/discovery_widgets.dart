import 'package:material_ui/material_ui.dart';

import '../domain/discovery_models.dart';

/// Kartu toko: nama, jarak, rating, status buka, ongkir, min order. Kartu berbayangan lembut tanpa garis.
class StoreCardTile extends StatelessWidget {
  const StoreCardTile({super.key, required this.store, required this.onTap});
  final StoreCard store;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: 'disc_store_card_${store.id}',
      child: Card(
        elevation: 2,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  store.name,
                  style: t.titleMedium?.copyWith(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: 4),
                Text(
                  '${formatKm(store.distanceM)} · ${store.isOpen ? 'Buka' : 'Tutup'}'
                  '${store.rating != null ? ' · ★ ${store.rating!.toStringAsFixed(1)}' : ''}',
                  style: t.bodySmall,
                ),
                Text(
                  'Ongkir ${store.fee == 0 ? 'Gratis' : formatRupiah(store.fee)}'
                  '${store.minOrder > 0 ? ' · Min ${formatRupiah(store.minOrder)}' : ''}',
                  style: t.bodySmall,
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
        elevation: 2,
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
    child: const Padding(
      padding: EdgeInsets.all(24),
      child: Text(
        'Belum ada toko di sekitar Anda. Coba perbesar radius pencarian.',
        textAlign: TextAlign.center,
      ),
    ),
  );
}
