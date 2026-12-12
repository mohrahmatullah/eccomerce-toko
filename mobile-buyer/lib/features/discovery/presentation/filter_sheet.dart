import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../data/discovery_api.dart';
import '../domain/discovery_models.dart';

/// Lembar filter: kategori, harga min/maks, hanya yang buka, urutan produk.
Future<DiscoveryFilter?> showFilterSheet(
  BuildContext context,
  DiscoveryFilter current,
  List<CategoryOption> categories,
) => showModalBottomSheet<DiscoveryFilter>(
  context: context,
  isScrollControlled: true,
  builder: (_) => _FilterSheet(current: current, categories: categories),
);

class _FilterSheet extends StatefulWidget {
  const _FilterSheet({required this.current, required this.categories});
  final DiscoveryFilter current;
  final List<CategoryOption> categories;

  @override
  State<_FilterSheet> createState() => _FilterSheetState();
}

class _FilterSheetState extends State<_FilterSheet> {
  late final _min = TextEditingController(
    text: widget.current.minPrice?.toString() ?? '',
  );
  late final _max = TextEditingController(
    text: widget.current.maxPrice?.toString() ?? '',
  );
  late String? _category = widget.current.categoryId;
  late bool _open = widget.current.openOnly;
  late String _sort = widget.current.productSort;
  String? _error;

  @override
  void dispose() {
    _min.dispose();
    _max.dispose();
    super.dispose();
  }

  void _apply() {
    final e = validatePriceRange(_min.text, _max.text);
    if (e != null) return setState(() => _error = e);
    Navigator.pop(
      context,
      DiscoveryFilter(
        categoryId: _category,
        minPrice: int.tryParse(_min.text.trim()),
        maxPrice: int.tryParse(_max.text.trim()),
        openOnly: _open,
        productSort: _sort,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: EdgeInsets.fromLTRB(
        16,
        16,
        16,
        16 + MediaQuery.of(context).viewInsets.bottom,
      ),
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              'Filter',
              style: Theme.of(context).textTheme.titleLarge
                  ?.copyWith(fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 12),
            Semantics(
              identifier: 'disc_filter_category',
              child: DropdownButtonFormField<String?>(
                isExpanded: true,
                initialValue: _category,
                decoration: const InputDecoration(labelText: 'Kategori'),
                items: [
                  const DropdownMenuItem<String?>(
                    value: null,
                    child: Text('Semua'),
                  ),
                  for (final c in widget.categories)
                    DropdownMenuItem<String?>(value: c.id, child: Text(c.name)),
                ],
                onChanged: (v) => setState(() => _category = v),
              ),
            ),
            const SizedBox(height: 12),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Semantics(
                    identifier: 'disc_filter_price_min',
                    child: TextField(
                      controller: _min,
                      keyboardType: TextInputType.number,
                      decoration: const InputDecoration(
                        labelText: 'Harga minimum',
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Semantics(
                    identifier: 'disc_filter_price_max',
                    child: TextField(
                      controller: _max,
                      keyboardType: TextInputType.number,
                      decoration: const InputDecoration(
                        labelText: 'Harga maksimum',
                      ),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            DropdownButtonFormField<String>(
              isExpanded: true,
              initialValue: _sort,
              decoration: const InputDecoration(labelText: 'Urutkan produk'),
              items: const [
                DropdownMenuItem(value: 'distance', child: Text('Terdekat')),
                DropdownMenuItem(
                  value: 'price_asc',
                  child: Text('Harga terendah'),
                ),
                DropdownMenuItem(
                  value: 'price_desc',
                  child: Text('Harga tertinggi'),
                ),
                DropdownMenuItem(value: 'newest', child: Text('Terbaru')),
              ],
              onChanged: (v) => setState(() => _sort = v ?? 'distance'),
            ),
            Semantics(
              identifier: 'disc_filter_open_only',
              child: SwitchListTile(
                title: const Text('Hanya yang buka'),
                value: _open,
                onChanged: (v) => setState(() => _open = v),
              ),
            ),
            if (_error != null)
              Semantics(
                identifier: 'disc_filter_error',
                container: true,
                child: DdkNotice(
                  _error!,
                  icon: Icons.error_outline,
                  tone: DdkTone.danger,
                ),
              ),
            const SizedBox(height: 8),
            Semantics(
              identifier: 'disc_filter_apply',
              child: FilledButton(
                style: FilledButton.styleFrom(
                  backgroundColor: AppTokens.accent,
                  foregroundColor: AppTokens.onAccent,
                  minimumSize: const Size.fromHeight(52),
                ),
                onPressed: _apply,
                child: const Text('Terapkan'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
