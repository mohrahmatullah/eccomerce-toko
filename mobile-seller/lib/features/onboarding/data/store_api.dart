import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/location/gps_gate_host.dart';
import '../../../core/location/location_service.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';

/// Status toko milik penjual (`GET /seller/store`).
class MyStore {
  const MyStore({
    required this.id,
    required this.name,
    required this.status,
    required this.statusReason,
    required this.radiusM,
    required this.openManual,
    required this.openEffective,
    required this.offline,
    required this.locationPending,
    this.autoClosed = false,
    this.lat,
    this.lng,
  });

  factory MyStore.fromJson(Map<String, dynamic> j) => MyStore(
    id: j['id'] as String,
    name: j['name'] as String,
    status: j['status'] as String,
    statusReason: j['status_reason'] as String?,
    radiusM: (j['delivery_radius_m'] as num).toInt(),
    openManual: j['open_manual'] as bool,
    openEffective: j['open_effective'] as bool,
    offline: j['offline'] as bool,
    locationPending: j['location_pending'] as bool,
    autoClosed: j['auto_closed'] == true,
    lat: ((j['location'] as Map<String, dynamic>?)?['lat'] as num?)?.toDouble(),
    lng: ((j['location'] as Map<String, dynamic>?)?['lng'] as num?)?.toDouble(),
  );

  final String id;
  final String name;
  final String status;
  final String? statusReason;
  final int radiusM;
  final bool openManual;
  final bool openEffective;
  final bool offline;
  final bool locationPending;

  /// Ditutup otomatis karena pesanan terlewat beruntun (peringatan sampai dibuka lagi).
  final bool autoClosed;

  /// Titik toko milik sendiri (pin di peta).
  final double? lat;
  final double? lng;
}

class OnboardingDraft {
  const OnboardingDraft({required this.step, required this.data});
  final int step;
  final Map<String, dynamic> data;
}

/// Berkas yang dipilih penjual (isi di memori; tidak ditulis ke log).
class KycFile {
  const KycFile({required this.name, required this.mime, required this.bytes});
  final String name;
  final String mime;
  final Uint8List bytes;
}

abstract class StoreApi {
  /// `null` bila penjual belum punya toko (404).
  Future<MyStore?> myStore();
  Future<OnboardingDraft?> draft();
  Future<void> saveDraft(int step, Map<String, dynamic> data);
  Future<String> upload(KycFile file, String purpose);
  Future<void> submit(Map<String, dynamic> payload);
  Future<void> setOpen(bool open);
  Future<void> setRadius(int radiusM);
  Future<void> requestLocation(double lat, double lng);
  Future<void> heartbeat();
}

class DioStoreApi implements StoreApi {
  DioStoreApi(this._dio, this._location);
  final Dio _dio;
  final LocationService _location;
  static final _auth = Options(extra: {'auth': true});
  static final _gps = Options(extra: {'auth': true, 'integrity': true});

  /// Titik toko + sinyal perangkat (akurasi, mock) agar server menolak lokasi palsu (SEC-12/15).
  Future<Map<String, dynamic>> _fix(double lat, double lng) async {
    final d = await _location.currentFix();
    return {
      'lat': lat,
      'lng': lng,
      'accuracy_m': d?.accuracyM ?? 10.0,
      'is_mock': d?.isMock ?? false,
      'provider': 'fused',
      'captured_at': DateTime.now().toUtc().toIso8601String(),
    };
  }

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  @override
  Future<MyStore?> myStore() => _guard(() async {
    try {
      final r = await _dio.get<Map<String, dynamic>>(
        '/seller/store',
        options: _auth,
      );
      return MyStore.fromJson(r.data!['data'] as Map<String, dynamic>);
    } on DioException catch (e) {
      if (e.response?.statusCode == 404) return null;
      rethrow;
    }
  });

  @override
  Future<OnboardingDraft?> draft() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/store/onboarding/draft',
      options: _auth,
    );
    final d = r.data!['data'];
    if (d is! Map) return null;
    return OnboardingDraft(
      step: (d['step'] as num).toInt(),
      data: Map<String, dynamic>.from(d['data'] as Map),
    );
  });

  @override
  Future<void> saveDraft(int step, Map<String, dynamic> data) => _guard(
    () => _dio.put<void>(
      '/seller/store/onboarding/draft',
      data: {'step': step, 'data': data},
      options: _auth,
    ),
  );

  @override
  Future<String> upload(KycFile file, String purpose) => _guard(() async {
    final presign = await _dio.post<Map<String, dynamic>>(
      '/seller/media/presign',
      data: {
        'purpose': purpose,
        'mime_type': file.mime,
        'size_bytes': file.bytes.length,
        'sha256': sha256.convert(file.bytes).toString(),
      },
      options: _auth,
    );
    final p = presign.data!['data'] as Map<String, dynamic>;
    final form = FormData.fromMap({
      ...Map<String, dynamic>.from(p['headers'] as Map),
      'file': MultipartFile.fromBytes(file.bytes, filename: file.name),
    });
    // Unggah langsung ke storage: tanpa header/interceptor API.
    await Dio().post<void>(p['upload_url'] as String, data: form);
    final id = p['media_id'] as String;
    final done = await _dio.post<Map<String, dynamic>>(
      '/seller/media/$id/complete',
      options: _auth,
    );
    final verified =
        (done.data!['data'] as Map<String, dynamic>)['verified'] == true;
    if (!verified) {
      throw const ApiException(
        status: 422,
        code: 'MEDIA_NOT_VERIFIED',
        message: 'Berkas tidak lolos pemeriksaan. Gunakan foto lain.',
      );
    }
    return id;
  });

  @override
  Future<void> submit(Map<String, dynamic> payload) => _guard(() async {
    final loc = payload['location'] as Map<String, dynamic>;
    final body = {
      ...payload,
      'location': await _fix(
        (loc['lat'] as num).toDouble(),
        (loc['lng'] as num).toDouble(),
      ),
    };
    await _dio.post<void>(
      '/seller/store/onboarding',
      data: body,
      options: _gps,
    );
  });

  @override
  Future<void> setOpen(bool open) => _guard(
    () => _dio.put<void>(
      '/seller/store/open',
      data: {'open': open},
      options: _auth,
    ),
  );

  @override
  Future<void> setRadius(int radiusM) => _guard(
    () => _dio.put<void>(
      '/seller/store/radius',
      data: {'radius_m': radiusM},
      options: _auth,
    ),
  );

  @override
  Future<void> requestLocation(double lat, double lng) => _guard(
    () async => _dio.put<void>(
      '/seller/store/location',
      data: await _fix(lat, lng),
      options: _gps,
    ),
  );

  @override
  Future<void> heartbeat() => _guard(
    () => _dio.post<void>('/seller/heartbeat', data: {}, options: _auth),
  );
}

final storeApiProvider = Provider<StoreApi>(
  (ref) =>
      DioStoreApi(ref.watch(dioProvider), ref.watch(locationServiceProvider)),
);

/// Pemilih foto (kamera/galeri); diganti fake di tes.
abstract class FilePicker {
  Future<KycFile?> pick();
}
