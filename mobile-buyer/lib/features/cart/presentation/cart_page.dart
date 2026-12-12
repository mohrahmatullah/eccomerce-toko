import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/widgets/ddk_layout.dart';
import '../../../core/network/error_mapper.dart';
import '../data/cart_api.dart';
import '../domain/cart_models.dart';

/// Tambah produk ke keranjang; toko berbeda memunculkan dialog "Ganti keranjang?" (`replace_cart`).
/// Mengembalikan `true` bila item masuk.
Future<bool> addToCart(
  BuildContext context,
  WidgetRef ref,
  String productId,
  double qty,
) async {
  final api = ref.read(cartApiProvider);
  final messenger = ScaffoldMessenger.of(context);
  try {
    await api.putItem(productId, qty);
    return true;
  } on ApiException catch (e) {
    if (e.code != 'CART_STORE_MISMATCH') {
      messenger.showSnackBar(SnackBar(content: Text(e.message)));
      return false;
    }
  }
  if (!context.mounted) return false;
  final replace = await showDialog<bool>(
    context: context,
    builder: (ctx) => Semantics(
      identifier: 'cart_replace_dialog',
      child: AlertDialog(
        title: const Text('Ganti keranjang?'),
        content: const Text(
          'Keranjang berisi produk dari toko lain. Ganti dengan produk ini?',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Batal'),
          ),
          Semantics(
            identifier: 'cart_replace_confirm',
            child: FilledButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: const Text('Ganti'),
            ),
          ),
        ],
      ),
    ),
  );
  if (replace != true) return false;
  try {
    await api.putItem(productId, qty, replaceCart: true);
    return true;
  } on ApiException catch (e) {
    messenger.showSnackBar(SnackBar(content: Text(e.message)));
    return false;
  }
}

/// Keranjang: item, qty, subtotal (hasil server); item tak tersedia ditandai dan memblokir checkout.
class CartPage extends ConsumerStatefulWidget {
  const CartPage({super.key});

  @override
  ConsumerState<CartPage> createState() => _CartPageState();
}

class _CartPageState extends ConsumerState<CartPage> {
  Cart? _cart;
  String? _error;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _run(() => ref.read(cartApiProvider).cart());
  }

  Future<void> _run(Future<Cart> Function() f) async {
    setState(() => _busy = true);
    try {
      final c = await f();
      if (mounted) setState(() => _cart = c);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Langkah qty = 1; produk berlangkah desimal diatur dari detail produk (server memvalidasi).
  void _bump(CartLine l, double delta) {
    final q = l.qty + delta;
    _run(
      () => ref
          .read(cartApiProvider)
          .putItem(l.productId, q < 0 ? 0 : (q * 1000).round() / 1000),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = _cart;
    return Scaffold(
      appBar: AppBar(title: const Text('Keranjang')),
      body: _error != null
          ? Center(child: Text(_error!))
          : c == null
          ? const Center(child: CircularProgressIndicator())
          : Semantics(
              identifier: 'cart_screen',
              child: c.isEmpty
                  ? const DdkEmptyState(
                      icon: Icons.shopping_cart_outlined,
                      title: 'Keranjang masih kosong.',
                      message: 'Pilih produk dari toko di sekitar Anda.',
                    )
                  : Column(
                      children: [
                        Padding(
                          padding: const EdgeInsets.all(16),
                          child: Align(
                            alignment: Alignment.centerLeft,
                            child: Text(
                              c.storeName ?? '',
                              style: Theme.of(context).textTheme.titleMedium,
                            ),
                          ),
                        ),
                        Expanded(
                          child: ListView(
                            children: [for (final l in c.lines) _tile(l)],
                          ),
                        ),
                        Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              Semantics(
                                identifier: 'cart_subtotal',
                                child: Text(
                                  'Subtotal ${rupiah(c.subtotal)}',
                                  style: Theme.of(context).textTheme.titleLarge,
                                ),
                              ),
                              if (!c.allAvailable)
                                const Text(
                                  'Ada produk yang tidak tersedia. Hapus untuk lanjut.',
                                ),
                              const SizedBox(height: 8),
                              Semantics(
                                identifier: 'cart_checkout',
                                child: FilledButton(
                                  onPressed: c.allAvailable && !_busy
                                      ? () => context.push('/checkout')
                                      : null,
                                  child: const Text('Checkout'),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
            ),
    );
  }

  Widget _tile(CartLine l) => Semantics(
    identifier: 'cart_item_${l.productId}',
    child: ListTile(
      title: Text(l.name),
      subtitle: Text(
        '${rupiah(l.unitPrice)} / ${l.unit} · ${formatQty(l.qty)} ${l.unit}'
        '${l.available ? '' : ' · Tidak tersedia'}',
      ),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            identifier: 'cart_qty_minus_${l.productId}',
            child: IconButton(
              icon: const Icon(Icons.remove),
              tooltip: 'Kurangi',
              onPressed: _busy ? null : () => _bump(l, -1),
            ),
          ),
          Semantics(
            identifier: 'cart_qty_plus_${l.productId}',
            child: IconButton(
              icon: const Icon(Icons.add),
              tooltip: 'Tambah',
              onPressed: _busy ? null : () => _bump(l, 1),
            ),
          ),
        ],
      ),
    ),
  );
}
