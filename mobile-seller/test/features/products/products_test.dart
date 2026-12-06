import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/products/data/products_api.dart';
import 'package:seller/features/products/domain/product_rules.dart';
import 'package:seller/features/products/presentation/products_page.dart';

class FakeProductsApi implements ProductsApi {
  final calls = <String>[];
  @override
  Future<List<SellerProduct>> list({String? q}) async => const [
    SellerProduct(
      id: 'p1',
      name: 'Beras',
      price: 15000,
      unit: 'kg',
      stock: 2.5,
      status: 'ACTIVE',
    ),
  ];
  @override
  Future<void> setStock(String id, double stock) async =>
      calls.add('stock:$id:$stock');
  @override
  Future<void> setStatus(String id, String status) async =>
      calls.add('status:$id:$status');
}

void main() {
  test('aturan produk: nama, harga bulat, stok 3 desimal', () {
    expect(validateProductName('ab'), isNotNull);
    expect(validateProductName('Beras'), isNull);
    expect(validateProductPrice('15000'), isNull);
    expect(validateProductPrice('1500.5'), isNotNull);
    expect(validateProductPrice('0'), isNotNull);
    expect(validateProductStock('2,5'), isNull);
    expect(validateProductStock('-1'), isNotNull);
    expect(validateProductStock('1.2345'), isNotNull);
  });

  testWidgets('daftar produk menampilkan item dan mengubah status', (t) async {
    final api = FakeProductsApi();
    await t.pumpWidget(
      ProviderScope(
        overrides: [productsApiProvider.overrideWithValue(api)],
        child: const MaterialApp(home: ProductsPage()),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('Beras'), findsOneWidget);
    await t.tap(find.byType(Switch));
    await t.pumpAndSettle();
    expect(api.calls, ['status:p1:INACTIVE']);
  });
}
