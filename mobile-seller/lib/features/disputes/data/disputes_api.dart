import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/dispute_models.dart';

abstract class DisputesApi {
  Future<List<Dispute>> list();
  Future<Dispute> detail(String id);
  Future<void> accept(String id);
  Future<void> contest(String id, String message, List<String> mediaIds);
  Future<void> markPaid(String refundId, String note);
  Future<void> returnPickedUp(String id);
}

class DioDisputesApi implements DisputesApi {
  DioDisputesApi(this._dio);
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
  Future<List<Dispute>> list() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/disputes',
      options: _auth,
    );
    return [
      for (final d in r.data!['data'] as List)
        Dispute.fromJson(d as Map<String, dynamic>),
    ];
  });

  @override
  Future<Dispute> detail(String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/disputes/$id',
      options: _auth,
    );
    return Dispute.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  Future<void> _post(String path, Map<String, dynamic> body) =>
      _guard(() async {
        await _dio.post<void>(path, data: body, options: _auth);
      });

  @override
  Future<void> accept(String id) =>
      _post('/seller/disputes/$id/respond', {'action': 'ACCEPT'});

  @override
  Future<void> contest(String id, String message, List<String> mediaIds) =>
      _post('/seller/disputes/$id/respond', {
        'action': 'CONTEST',
        'message': message,
        'media_ids': mediaIds,
      });

  @override
  Future<void> markPaid(String refundId, String note) =>
      _post('/seller/refunds/$refundId/mark-paid', {'note': note});

  @override
  Future<void> returnPickedUp(String id) =>
      _post('/seller/disputes/$id/return-picked-up', {});
}

final disputesApiProvider = Provider<DisputesApi>(
  (ref) => DioDisputesApi(ref.watch(dioProvider)),
);
