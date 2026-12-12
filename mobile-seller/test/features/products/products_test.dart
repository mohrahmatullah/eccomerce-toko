import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/products/data/products_api.dart';
import 'package:seller/features/products/domain/product_rules.dart';
import 'package:seller/features/onboarding/data/store_api.dart';
import 'package:seller/features/onboarding/presentation/onboarding_page.dart'
    show filePickerProvider;
import 'package:seller/features/products/presentation/product_form_page.dart';
import 'package:seller/features/products/presentation/products_page.dart';

class FakeProductsApi implements ProductsApi {
  final calls = <String>[];
  Map<String, dynamic>? created;
  @override
  Future<List<CategoryOption>> categories() async => const [
    CategoryOption('c1', 'Sayur'),
  ];
  @override
  Future<String?> create(Map<String, dynamic> body) async {
    created = body;
    return null;
  }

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

class FakePicker implements FilePicker {
  @override
  Future<KycFile?> pick() async => KycFile(
    name: 'a.jpg',
    mime: 'image/jpeg',
    bytes: Uint8List.fromList([1, 2, 3]),
  );
}

class FakeUploadApi implements StoreApi {
  final purposes = <String>[];
  @override
  Future<String> upload(KycFile file, String purpose) async {
    purposes.add(purpose);
    return 'media-1';
  }

  @override
  dynamic noSuchMethod(Invocation i) =>
      throw UnimplementedError('${i.memberName}');
}

Finder byId(String id) => find.bySemanticsIdentifier(id);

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

  testWidgets('form produk: validasi inline lalu kirim dengan foto', (t) async {
    final api = FakeProductsApi();
    final up = FakeUploadApi();
    await t.pumpWidget(
      ProviderScope(
        overrides: [
          productsApiProvider.overrideWithValue(api),
          storeApiProvider.overrideWithValue(up),
          filePickerProvider.overrideWithValue(FakePicker()),
        ],
        child: MaterialApp.router(
          routerConfig: GoRouter(
            routes: [
              GoRoute(path: '/', builder: (_, _) => const ProductFormPage()),
              GoRoute(path: '/products', builder: (_, _) => const SizedBox()),
            ],
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.ensureVisible(byId('prd_save_button'));
    await t.tap(byId('prd_save_button'));
    await t.pumpAndSettle();
    expect(
      find.text('Nama produk harus 3 sampai 100 karakter.'),
      findsOneWidget,
    );
    expect(find.text('Minimal 1 foto produk.'), findsOneWidget);
    expect(api.created, isNull);
    await t.enterText(
      find.descendant(
        of: byId('prd_name_input'),
        matching: find.byType(TextField),
      ),
      'Tomat',
    );
    await t.enterText(
      find.descendant(
        of: byId('prd_price_input'),
        matching: find.byType(TextField),
      ),
      '12000',
    );
    await t.tap(byId('prd_category_select'));
    await t.pumpAndSettle();
    await t.tap(find.text('Sayur').last);
    await t.pumpAndSettle();
    await t.ensureVisible(byId('prd_photo_button'));
    await t.pump();
    await t.tap(byId('prd_photo_button'));
    await t.pumpAndSettle();
    expect(up.purposes, ['PRODUCT']);
    await t.ensureVisible(byId('prd_save_button'));
    await t.tap(byId('prd_save_button'));
    await t.pumpAndSettle();
    expect(api.created?['price'], 12000);
    expect(api.created?['media_ids'], ['media-1']);
    expect(api.created?['category_id'], 'c1');
  });
}
