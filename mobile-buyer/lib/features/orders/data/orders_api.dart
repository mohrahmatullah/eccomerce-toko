import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/order_models.dart';

abstract class OrdersApi {
  Future<List<OrderSummary>> list();
  Future<OrderDetail> detail(String id);
  Future<void> cancel(String id, String reasonCode);
  Future<Handover> handover(String id);
  Future<void> confirmReceived(String id);
}

class DioOrdersApi implements OrdersApi {
  DioOrdersApi(this._dio);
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
  Future<List<OrderSummary>> list() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/orders',
      options: _auth,
    );
    return [
      for (final o in r.data!['data'] as List)
        OrderSummary.fromJson(o as Map<String, dynamic>),
    ];
  });

  @override
  Future<OrderDetail> detail(String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/orders/$id',
      options: _auth,
    );
    return OrderDetail.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> cancel(String id, String reasonCode) => _guard(() async {
    await _dio.post<void>(
      '/buyer/orders/$id/cancel',
      data: {'reason_code': reasonCode},
      options: _auth,
    );
  });

  @override
  Future<Handover> handover(String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/orders/$id/handover',
      options: _auth,
    );
    return Handover.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> confirmReceived(String id) => _guard(() async {
    await _dio.post<void>(
      '/buyer/orders/$id/confirm-received',
      data: <String, dynamic>{},
      options: _auth,
    );
  });
}

final ordersApiProvider = Provider<OrdersApi>(
  (ref) => DioOrdersApi(ref.watch(dioProvider)),
);
