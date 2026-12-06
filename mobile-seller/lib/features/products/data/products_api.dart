import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';

class SellerProduct {
  const SellerProduct({
    required this.id,
    required this.name,
    required this.price,
    required this.unit,
    required this.stock,
    required this.status,
  });

  factory SellerProduct.fromJson(Map<String, dynamic> j) => SellerProduct(
    id: j['id'] as String,
    name: j['name'] as String,
    price: (j['price'] as num).toInt(),
    unit: j['unit'] as String,
    stock: (j['stock'] as num?)?.toDouble() ?? 0,
    status: j['status'] as String,
  );

  final String id;
  final String name;
  final int price;
  final String unit;
  final double stock;

  /// ACTIVE, INACTIVE, atau OUT_OF_STOCK (turunan stok).
  final String status;
}

abstract class ProductsApi {
  Future<List<SellerProduct>> list({String? q});
  Future<void> setStock(String id, double stock);
  Future<void> setStatus(String id, String status);
}

class DioProductsApi implements ProductsApi {
  DioProductsApi(this._dio);
  final Dio _dio;
  static final _auth = Options(extra: {'auth': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  @override
  Future<List<SellerProduct>> list({String? q}) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/products',
      queryParameters: {if (q != null && q.isNotEmpty) 'q': q},
      options: _auth,
    );
    return [
      for (final j in r.data!['data'] as List)
        SellerProduct.fromJson(j as Map<String, dynamic>),
    ];
  });

  @override
  Future<void> setStock(String id, double stock) => _guard(
    () => _dio.patch<void>(
      '/seller/products/$id/stock',
      data: {'stock': stock},
      options: _auth,
    ),
  );

  @override
  Future<void> setStatus(String id, String status) => _guard(
    () => _dio.patch<void>(
      '/seller/products/$id/status',
      data: {'status': status},
      options: _auth,
    ),
  );
}

final productsApiProvider = Provider<ProductsApi>(
  (ref) => DioProductsApi(ref.watch(dioProvider)),
);
