import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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
}

class DioStoreApi implements StoreApi {
  DioStoreApi(this._dio);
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
  Future<void> submit(Map<String, dynamic> payload) => _guard(
    () => _dio.post<void>(
      '/seller/store/onboarding',
      data: payload,
      options: _auth,
    ),
  );
}

final storeApiProvider = Provider<StoreApi>(
  (ref) => DioStoreApi(ref.watch(dioProvider)),
);

/// Pemilih foto (kamera/galeri); diganti fake di tes.
abstract class FilePicker {
  Future<KycFile?> pick();
}
