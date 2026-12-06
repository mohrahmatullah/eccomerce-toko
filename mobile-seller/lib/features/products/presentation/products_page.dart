import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../data/products_api.dart';
import '../domain/product_rules.dart';

/// Daftar produk penjual: stok inline dan aktif/nonaktif.
class ProductsPage extends ConsumerStatefulWidget {
  const ProductsPage({super.key});

  @override
  ConsumerState<ProductsPage> createState() => _ProductsPageState();
}

class _ProductsPageState extends ConsumerState<ProductsPage> {
  List<SellerProduct> _items = const [];
  String? _error;
  var _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final items = await ref.read(productsApiProvider).list();
      if (mounted) setState(() => _items = items);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _run(Future<void> Function(ProductsApi) action) async {
    try {
      await action(ref.read(productsApiProvider));
      await _load();
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _editStock(SellerProduct p) async {
    final c = TextEditingController(text: '${p.stock}');
    String? err;
    final value = await showDialog<double>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, set) => AlertDialog(
          title: Text('Stok ${p.name}'),
          content: Semantics(
            identifier: 'prd_stock_input',
            child: TextField(
              controller: c,
              keyboardType: const TextInputType.numberWithOptions(
                decimal: true,
              ),
              decoration: InputDecoration(errorText: err),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('Batal'),
            ),
            Semantics(
              identifier: 'prd_stock_save',
              child: FilledButton(
                onPressed: () {
                  final e = validateProductStock(c.text);
                  if (e != null) return set(() => err = e);
                  Navigator.pop(ctx, double.parse(c.text.replaceAll(',', '.')));
                },
                child: const Text('Simpan'),
              ),
            ),
          ],
        ),
      ),
    );
    if (value != null) await _run((api) => api.setStock(p.id, value));
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Produk')),
      floatingActionButton: Semantics(
        identifier: 'prd_add_button',
        child: FloatingActionButton.extended(
          onPressed: () => context.go('/products/new'),
          label: const Text('Tambah produk'),
        ),
      ),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : Column(
              children: [
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.all(16),
                    child: Semantics(
                      identifier: 'prd_error',
                      child: Text(_error!),
                    ),
                  ),
                Expanded(
                  child: _items.isEmpty
                      ? Center(
                          child: Semantics(
                            identifier: 'prd_empty',
                            child: const Text('Belum ada produk.'),
                          ),
                        )
                      : ListView(
                          children: [
                            for (final p in _items)
                              Semantics(
                                identifier: 'prd_item_${p.id}',
                                child: ListTile(
                                  title: Text(p.name),
                                  subtitle: Text(
                                    'Rp${p.price} / ${p.unit} · stok ${p.stock} · ${p.status}',
                                  ),
                                  onTap: () => _editStock(p),
                                  trailing: Switch(
                                    value: p.status == 'ACTIVE',
                                    onChanged: (on) => _run(
                                      (api) => api.setStatus(
                                        p.id,
                                        on ? 'ACTIVE' : 'INACTIVE',
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                          ],
                        ),
                ),
              ],
            ),
    );
  }
}
