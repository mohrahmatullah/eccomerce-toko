import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../../onboarding/data/store_api.dart';
import '../../onboarding/presentation/onboarding_page.dart'
    show filePickerProvider;
import '../data/products_api.dart';
import '../domain/product_rules.dart';

/// Form tambah produk: nama, kategori, harga, stok, 1-5 foto (galeri/kamera sistem).
class ProductFormPage extends ConsumerStatefulWidget {
  const ProductFormPage({super.key});

  @override
  ConsumerState<ProductFormPage> createState() => _ProductFormPageState();
}

class _ProductFormPageState extends ConsumerState<ProductFormPage> {
  final _name = TextEditingController();
  final _price = TextEditingController();
  final _stock = TextEditingController(text: '1');
  List<CategoryOption> _cats = const [];
  String? _category;
  final _media = <String>[];
  final _errors = <String, String>{};
  String? _error;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    ref
        .read(productsApiProvider)
        .categories()
        .then((c) {
          if (mounted) setState(() => _cats = c);
        })
        .catchError((_) {});
  }

  @override
  void dispose() {
    _name.dispose();
    _price.dispose();
    _stock.dispose();
    super.dispose();
  }

  Future<void> _addPhoto() async {
    if (_media.length >= 5) return;
    try {
      final file = await ref.read(filePickerProvider).pick();
      if (file == null) return;
      setState(() => _busy = true);
      final id = await ref.read(storeApiProvider).upload(file, 'PRODUCT');
      setState(() {
        _media.add(id);
        _errors.remove('photo');
      });
    } on ApiException catch (e) {
      setState(() => _errors['photo'] = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  bool _validate() {
    _errors
      ..clear()
      ..addAll({
        'name': ?validateProductName(_name.text),
        'price': ?validateProductPrice(_price.text),
        'stock': ?validateProductStock(_stock.text),
        if (_category == null) 'category': 'Pilih kategori.',
        if (_media.isEmpty) 'photo': 'Minimal 1 foto produk.',
      });
    setState(() {});
    return _errors.isEmpty;
  }

  Future<void> _submit() async {
    if (!_validate()) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref.read(productsApiProvider).create({
        'name': _name.text.trim(),
        'category_id': _category,
        'price': int.parse(_price.text.trim()),
        'unit': 'pcs',
        'track_stock': true,
        'stock': double.parse(_stock.text.trim().replaceAll(',', '.')),
        'status': 'ACTIVE',
        'media_ids': _media,
      });
      if (mounted) context.go('/products');
    } on ApiException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AuthScaffold(
      title: 'Tambah produk',
      children: [
        AuthTextField(
          id: 'prd_name_input',
          label: 'Nama produk',
          controller: _name,
        ),
        AuthErrorText(_errors['name']),
        const SizedBox(height: 12),
        Semantics(
          identifier: 'prd_category_select',
          child: DropdownButtonFormField<String>(
            initialValue: _category,
            decoration: const InputDecoration(labelText: 'Kategori'),
            items: [
              for (final c in _cats)
                DropdownMenuItem(value: c.id, child: Text(c.name)),
            ],
            onChanged: (v) => setState(() => _category = v),
          ),
        ),
        AuthErrorText(_errors['category']),
        const SizedBox(height: 12),
        AuthTextField(
          id: 'prd_price_input',
          label: 'Harga (Rupiah)',
          controller: _price,
          keyboard: TextInputType.number,
        ),
        AuthErrorText(_errors['price']),
        const SizedBox(height: 12),
        AuthTextField(
          id: 'prd_stock_field',
          label: 'Stok',
          controller: _stock,
          keyboard: const TextInputType.numberWithOptions(decimal: true),
        ),
        AuthErrorText(_errors['stock']),
        const SizedBox(height: 12),
        AuthLinkButton(
          id: 'prd_photo_button',
          label: 'Tambah foto (${_media.length}/5)',
          onPressed: _busy ? () {} : _addPhoto,
        ),
        AuthErrorText(_errors['photo']),
        AuthErrorText(_error),
        const SizedBox(height: 16),
        AuthPrimaryButton(
          id: 'prd_save_button',
          label: 'Simpan',
          loading: _busy,
          onPressed: _submit,
        ),
      ],
    );
  }
}
