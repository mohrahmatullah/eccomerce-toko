import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/discovery_models.dart';

/// Titik pembeli untuk setiap permintaan (tidak pernah dikirim sebagai kebenaran kelayakan; server memutuskan).
class Spot {
  const Spot(this.lat, this.lng, {this.accuracyM = 10, this.isMock = false});
  final double lat;
  final double lng;
  final double accuracyM;
  final bool isMock;
  Map<String, dynamic> toQuery() => {
    'lat': lat,
    'lng': lng,
    'accuracy_m': accuracyM,
    if (isMock) 'is_mock': true,
  };
}

class CategoryOption {
  const CategoryOption(this.id, this.name);
  final String id;
  final String name;
}

abstract class DiscoveryApi {
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter,
  });
  Future<List<ProductCard>> products(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter,
  });
  Future<StoreDetail> store(Spot s, String id);
  Future<List<ProductCard>> storeProducts(Spot s, String id);
  Future<ProductDetail> product(Spot s, String id);
  Future<List<Review>> reviews(String storeId);
  Future<List<CategoryOption>> categories();
}

class DioDiscoveryApi implements DiscoveryApi {
  DioDiscoveryApi(this._dio);
  final Dio _dio;
  static final _auth = Options(extra: {'auth': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  Map<String, dynamic> _q(Spot s, int radiusM, String? q, DiscoveryFilter f) =>
      {
        ...s.toQuery(),
        'radius_m': radiusM,
        if (q != null && q.trim().length >= 2) 'q': q.trim(),
        ...f.toQuery(),
      };

  List<T> _list<T>(
    Response<Map<String, dynamic>> r,
    T Function(Map<String, dynamic>) f,
  ) => [for (final j in r.data!['data'] as List) f(j as Map<String, dynamic>)];

  @override
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) => _guard(
    () async => _list(
      await _dio.get<Map<String, dynamic>>(
        '/buyer/discover/stores',
        queryParameters: _q(s, radiusM, q, filter),
        options: _auth,
      ),
      StoreCard.fromJson,
    ),
  );

  @override
  Future<List<ProductCard>> products(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) => _guard(
    () async => _list(
      await _dio.get<Map<String, dynamic>>(
        '/buyer/discover/products',
        queryParameters: {
          ..._q(s, radiusM, q, filter),
          'sort': filter.productSort,
        },
        options: _auth,
      ),
      ProductCard.fromJson,
    ),
  );

  @override
  Future<StoreDetail> store(Spot s, String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/stores/$id',
      queryParameters: s.toQuery(),
      options: _auth,
    );
    return StoreDetail.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<List<ProductCard>> storeProducts(Spot s, String id) => _guard(
    () async => _list(
      await _dio.get<Map<String, dynamic>>(
        '/buyer/stores/$id/products',
        queryParameters: s.toQuery(),
        options: _auth,
      ),
      ProductCard.fromJson,
    ),
  );

  @override
  Future<ProductDetail> product(Spot s, String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/products/$id',
      queryParameters: s.toQuery(),
      options: _auth,
    );
    return ProductDetail.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<List<Review>> reviews(String storeId) => _guard(
    () async => _list(
      await _dio.get<Map<String, dynamic>>(
        '/buyer/stores/$storeId/reviews',
        options: _auth,
      ),
      Review.fromJson,
    ),
  );

  @override
  Future<List<CategoryOption>> categories() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>('/public/categories');
    final out = <CategoryOption>[];
    void walk(List nodes, String prefix) {
      for (final n in nodes) {
        final m = n as Map<String, dynamic>;
        final name = '$prefix${m['name']}';
        out.add(CategoryOption(m['id'] as String, name));
        walk((m['children'] as List?) ?? const [], '$name > ');
      }
    }

    walk(r.data!['data'] as List, '');
    return out;
  });
}

final discoveryApiProvider = Provider<DiscoveryApi>(
  (ref) => DioDiscoveryApi(ref.watch(dioProvider)),
);
