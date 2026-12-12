import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/cart/data/cart_api.dart';
import 'package:buyer/features/cart/domain/cart_models.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';

/// API keranjang/checkout palsu: merekam panggilan, jawaban dapat diatur per tes.
class FakeCartApi implements CartApi {
  Cart cartValue = const Cart(
    storeId: 's1',
    storeName: 'Toko Uji',
    lines: [
      CartLine(
        productId: 'p1',
        name: 'Tomat',
        unit: 'kg',
        unitPrice: 18000,
        qty: 1.5,
        lineTotal: 27000,
        available: true,
      ),
    ],
    subtotal: 27000,
  );
  List<SavedAddress> addressRows = const [
    SavedAddress(
      id: 'a1',
      label: 'Rumah',
      recipientName: 'Budi',
      addressText: 'Jl. Melati 12',
      lat: -6.2,
      lng: 106.8166,
    ),
  ];
  Quote quoteValue = const Quote(
    id: 'q1',
    subtotal: 27000,
    deliveryFee: 3000,
    total: 30000,
    distanceM: 1000,
    codLimit: 150000,
    mismatch: false,
    eligible: true,
    reasons: [],
  );
  final putCalls = <(String, double, bool)>[];
  final quoteCalls = <String>[];
  final placeKeys = <String>[];
  final placeQuotes = <String>[];
  final placeErrors = <ApiException>[];
  var mismatchOnce = false;

  @override
  Future<Cart> cart() async => cartValue;

  @override
  Future<Cart> putItem(
    String productId,
    double qty, {
    bool replaceCart = false,
  }) async {
    putCalls.add((productId, qty, replaceCart));
    if (!replaceCart && mismatchOnce) {
      mismatchOnce = false;
      throw const ApiException(
        status: 409,
        code: 'CART_STORE_MISMATCH',
        message: 'Keranjang berisi produk dari toko lain.',
      );
    }
    return cartValue;
  }

  @override
  Future<void> clear() async {}

  @override
  Future<List<SavedAddress>> addresses() async => addressRows;

  @override
  Future<SavedAddress> createAddress({
    required String name,
    required String phone,
    required String text,
    required Spot at,
  }) async {
    final a = SavedAddress(
      id: 'new',
      label: 'Rumah',
      recipientName: name,
      addressText: text,
      lat: at.lat,
      lng: at.lng,
    );
    addressRows = [a];
    return a;
  }

  @override
  Future<Quote> quote(
    String addressId,
    Spot gps, {
    bool confirmPin = false,
  }) async {
    quoteCalls.add(addressId);
    return quoteValue;
  }

  @override
  Future<PlacedOrder> placeOrder({
    required String quoteId,
    required String idempotencyKey,
    required Spot gps,
    String? note,
    bool confirmPin = false,
  }) async {
    placeKeys.add(idempotencyKey);
    placeQuotes.add(quoteId);
    if (placeErrors.isNotEmpty) throw placeErrors.removeAt(0);
    return PlacedOrder(
      id: 'o1',
      code: 'DDK-20261206-A1B2',
      total: quoteValue.total,
      expiresAt: DateTime.now().add(const Duration(minutes: 10)),
    );
  }
}
