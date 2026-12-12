import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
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
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: const Text('Keranjang')),
      body: _error != null
          ? DdkErrorState(message: _error!)
          : c == null
          ? const DdkLoadingList(count: 3)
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
                        Expanded(
                          child: ListView(
                            padding: const EdgeInsets.all(16),
                            children: [
                              Row(
                                children: [
                                  const Icon(
                                    Icons.storefront_outlined,
                                    size: 20,
                                    color: AppTokens.mutedForeground,
                                  ),
                                  const SizedBox(width: 8),
                                  Expanded(
                                    child: Text(
                                      c.storeName ?? '',
                                      style: t.titleMedium?.copyWith(
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                              const SizedBox(height: 8),
                              for (final l in c.lines) _tile(l),
                            ],
                          ),
                        ),
                        DecoratedBox(
                          decoration: BoxDecoration(
                            color: AppTokens.surface,
                            boxShadow: [
                              BoxShadow(
                                color: AppTokens.foreground.withValues(
                                  alpha: 0.08,
                                ),
                                blurRadius: 12,
                                offset: Offset(0, -2),
                              ),
                            ],
                          ),
                          child: SafeArea(
                            top: false,
                            child: Padding(
                              padding: const EdgeInsets.all(16),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Semantics(
                                    identifier: 'cart_subtotal',
                                    child: Text(
                                      'Subtotal ${rupiah(c.subtotal)}',
                                      style: t.titleLarge?.copyWith(
                                        fontWeight: FontWeight.w700,
                                      ),
                                    ),
                                  ),
                                  if (!c.allAvailable) ...[
                                    const SizedBox(height: 8),
                                    const DdkNotice(
                                      'Ada produk yang tidak tersedia. Hapus untuk lanjut.',
                                      tone: DdkTone.danger,
                                    ),
                                  ],
                                  const SizedBox(height: 12),
                                  Semantics(
                                    identifier: 'cart_checkout',
                                    child: FilledButton(
                                      style: FilledButton.styleFrom(
                                        backgroundColor: AppTokens.accent,
                                        foregroundColor: AppTokens.onAccent,
                                        minimumSize: const Size.fromHeight(52),
                                      ),
                                      onPressed: c.allAvailable && !_busy
                                          ? () => context.push('/checkout')
                                          : null,
                                      child: const Text('Checkout'),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
            ),
    );
  }

  Widget _tile(CartLine l) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: 'cart_item_${l.productId}',
      child: Card(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      l.name,
                      style: t.titleSmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      '${rupiah(l.unitPrice)} / ${l.unit} · ${formatQty(l.qty)} ${l.unit}'
                      '${l.available ? '' : ' · Tidak tersedia'}',
                      style: t.bodySmall?.copyWith(
                        color: l.available
                            ? AppTokens.mutedForeground
                            : AppTokens.danger,
                      ),
                    ),
                  ],
                ),
              ),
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
      ),
    );
  }
}
