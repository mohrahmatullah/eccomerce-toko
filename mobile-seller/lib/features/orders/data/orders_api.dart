import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/location/gps_gate_host.dart';
import '../../../core/location/location_service.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/order_models.dart';

abstract class OrdersApi {
  Future<List<OrderRow>> list();
  Future<OrderDetail> detail(String id);
  Future<void> accept(String id, int version);
  Future<void> reject(String id, String reasonCode);
  Future<void> cancel(String id, String reasonCode);
  Future<void> preparing(String id);
  Future<void> dispatch(String id);
  Future<void> location(String id);

  /// Tepat satu dari [pin] atau [qrPayload].
  Future<void> deliver(String id, {String? pin, String? qrPayload});
  Future<void> reissue(String id, String reason);
  Future<void> deliveryFailed(
    String id, {
    required String note,
    required String photoMediaId,
    required int contactAttempts,
  });
}

class DioOrdersApi implements OrdersApi {
  DioOrdersApi(this._dio, this._location);
  final Dio _dio;
  final LocationService _location;
  static final _auth = Options(extra: {'auth': true});
  static final _gps = Options(extra: {'auth': true, 'integrity': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  /// Fix perangkat beserta penanda mock; server menilai jarak, kecepatan, dan integritas.
  Future<Map<String, dynamic>> _fix() async {
    final d = await _location.currentFix();
    if (d == null) {
      throw const ApiException(
        status: 0,
        code: 'LOCATION_UNAVAILABLE',
        message: 'Lokasi belum tersedia. Aktifkan GPS lalu coba lagi.',
      );
    }
    return {
      'lat': d.lat,
      'lng': d.lng,
      'accuracy_m': d.accuracyM,
      'is_mock': d.isMock,
      'provider': 'fused',
      'captured_at': DateTime.now().toUtc().toIso8601String(),
    };
  }

  Future<void> _post(
    String id,
    String action,
    Map<String, dynamic> body, {
    bool gps = false,
  }) => _guard(() async {
    await _dio.post<void>(
      '/seller/orders/$id/$action',
      data: body,
      options: gps ? _gps : _auth,
    );
  });

  @override
  Future<List<OrderRow>> list() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/orders',
      options: _auth,
    );
    return [
      for (final o in r.data!['data'] as List)
        OrderRow.fromJson(o as Map<String, dynamic>),
    ];
  });

  @override
  Future<OrderDetail> detail(String id) => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/orders/$id',
      options: _auth,
    );
    return OrderDetail.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> accept(String id, int version) =>
      _post(id, 'accept', {'version': version});

  @override
  Future<void> reject(String id, String reasonCode) =>
      _post(id, 'reject', {'reason_code': reasonCode});

  @override
  Future<void> cancel(String id, String reasonCode) =>
      _post(id, 'cancel', {'reason_code': reasonCode});

  @override
  Future<void> preparing(String id) => _post(id, 'preparing', {});

  @override
  Future<void> dispatch(String id) async =>
      _post(id, 'dispatch', {'gps': await _fix()}, gps: true);

  @override
  Future<void> location(String id) async =>
      _post(id, 'location', {'gps': await _fix()}, gps: true);

  @override
  Future<void> deliver(String id, {String? pin, String? qrPayload}) async =>
      _post(id, 'deliver', {
        'pin': ?pin,
        'qr_payload': ?qrPayload,
        'gps': await _fix(),
      }, gps: true);

  @override
  Future<void> reissue(String id, String reason) =>
      _post(id, 'handover/reissue', {'reason': reason});

  @override
  Future<void> deliveryFailed(
    String id, {
    required String note,
    required String photoMediaId,
    required int contactAttempts,
  }) async => _post(id, 'delivery-failed', {
    'gps': await _fix(),
    'note': note,
    'photo_media_id': photoMediaId,
    'contact_attempts': contactAttempts,
  }, gps: true);
}

final ordersApiProvider = Provider<OrdersApi>(
  (ref) =>
      DioOrdersApi(ref.watch(dioProvider), ref.watch(locationServiceProvider)),
);
