import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../../discovery/data/discovery_api.dart';
import '../domain/cart_models.dart';

abstract class CartApi {
  Future<Cart> cart();
  Future<Cart> putItem(
    String productId,
    double qty, {
    bool replaceCart = false,
  });
  Future<void> clear();
  Future<List<SavedAddress>> addresses();
  Future<SavedAddress> createAddress({
    required String name,
    required String phone,
    required String text,
    required Spot at,
  });
  Future<Quote> quote(String addressId, Spot gps, {bool confirmPin = false});

  /// `idempotencyKey` dibuat sekali per percobaan; mengulang percobaan yang sama memakai kunci yang sama.
  Future<PlacedOrder> placeOrder({
    required String quoteId,
    required String idempotencyKey,
    required Spot gps,
    String? note,
    bool confirmPin = false,
  });
}

class DioCartApi implements CartApi {
  DioCartApi(this._dio);
  final Dio _dio;
  static final _auth = Options(extra: {'auth': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  Map<String, dynamic> _fix(Spot s) => {
    'lat': s.lat,
    'lng': s.lng,
    'accuracy_m': s.accuracyM,
    'is_mock': s.isMock,
    'captured_at': DateTime.now().toUtc().toIso8601String(),
  };

  @override
  Future<Cart> cart() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/cart',
      options: _auth,
    );
    return Cart.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<Cart> putItem(
    String productId,
    double qty, {
    bool replaceCart = false,
  }) => _guard(() async {
    final r = await _dio.put<Map<String, dynamic>>(
      '/buyer/cart/items/$productId',
      data: {'qty': qty, if (replaceCart) 'replace_cart': true},
      options: _auth,
    );
    return Cart.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> clear() => _guard(() async {
    await _dio.delete<void>('/buyer/cart', options: _auth);
  });

  @override
  Future<List<SavedAddress>> addresses() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/addresses',
      options: _auth,
    );
    return [
      for (final a in r.data!['data'] as List)
        SavedAddress.fromJson(a as Map<String, dynamic>),
    ];
  });

  @override
  Future<SavedAddress> createAddress({
    required String name,
    required String phone,
    required String text,
    required Spot at,
  }) => _guard(() async {
    final r = await _dio.post<Map<String, dynamic>>(
      '/buyer/addresses',
      data: {
        'label': 'Rumah',
        'recipient_name': name,
        'recipient_phone': phone,
        'address_text': text,
        'lat': at.lat,
        'lng': at.lng,
      },
      options: _auth,
    );
    return SavedAddress.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<Quote> quote(String addressId, Spot gps, {bool confirmPin = false}) =>
      _guard(() async {
        final r = await _dio.post<Map<String, dynamic>>(
          '/buyer/checkout/quote',
          data: {
            'address_id': addressId,
            'gps': _fix(gps),
            if (confirmPin) 'confirm_pin': true,
          },
          options: Options(extra: {'auth': true, 'integrity': true}),
        );
        return Quote.fromJson(r.data!['data'] as Map<String, dynamic>);
      });

  @override
  Future<PlacedOrder> placeOrder({
    required String quoteId,
    required String idempotencyKey,
    required Spot gps,
    String? note,
    bool confirmPin = false,
  }) => _guard(() async {
    final r = await _dio.post<Map<String, dynamic>>(
      '/buyer/orders',
      data: {
        'quote_id': quoteId,
        'gps': _fix(gps),
        if (note != null && note.trim().isNotEmpty) 'buyer_note': note.trim(),
        if (confirmPin) 'confirm_pin': true,
      },
      options: Options(
        extra: {'auth': true, 'integrity': true},
        headers: {'Idempotency-Key': idempotencyKey},
      ),
    );
    return PlacedOrder.fromJson(r.data!['data'] as Map<String, dynamic>);
  });
}

final cartApiProvider = Provider<CartApi>(
  (ref) => DioCartApi(ref.watch(dioProvider)),
);
