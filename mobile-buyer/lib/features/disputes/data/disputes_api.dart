import 'package:crypto/crypto.dart';
import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:image_picker/image_picker.dart';
import 'package:uuid/uuid.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/dispute_models.dart';

abstract class DisputesApi {
  Future<List<Dispute>> list();
  Future<Dispute> detail(String id);

  /// Unggah satu bukti; mengembalikan `media_id` terverifikasi.
  Future<String> uploadEvidence(EvidenceFile file);
  Future<void> open(
    String orderId, {
    required String reason,
    required String description,
    required int requestedAmount,
    required List<String> mediaIds,
    required String key,
  });
  Future<void> message(String id, String body);
  Future<void> confirmRefund(String id, {required bool received});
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
      '/buyer/disputes',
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
      '/buyer/disputes/$id',
      options: _auth,
    );
    return Dispute.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<String> uploadEvidence(EvidenceFile file) => _guard(() async {
    final presign = await _dio.post<Map<String, dynamic>>(
      '/buyer/media/presign',
      data: {
        'purpose': 'DISPUTE_PHOTO',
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
      '/buyer/media/$id/complete',
      options: _auth,
    );
    if ((done.data!['data'] as Map<String, dynamic>)['verified'] != true) {
      throw const ApiException(
        status: 422,
        code: 'MEDIA_NOT_VERIFIED',
        message: 'Berkas tidak lolos pemeriksaan. Gunakan foto lain.',
      );
    }
    return id;
  });

  @override
  Future<void> open(
    String orderId, {
    required String reason,
    required String description,
    required int requestedAmount,
    required List<String> mediaIds,
    required String key,
  }) => _guard(() async {
    await _dio.post<void>(
      '/buyer/orders/$orderId/disputes',
      data: {
        'reason': reason,
        'description': description,
        'requested_amount': requestedAmount,
        'media_ids': mediaIds,
      },
      options: Options(
        extra: {'auth': true},
        headers: {'Idempotency-Key': key},
      ),
    );
  });

  @override
  Future<void> message(String id, String body) => _guard(() async {
    await _dio.post<void>(
      '/buyer/disputes/$id/messages',
      data: {'body': body},
      options: _auth,
    );
  });

  @override
  Future<void> confirmRefund(String id, {required bool received}) =>
      _guard(() async {
        await _dio.post<void>(
          '/buyer/disputes/$id/refund/confirm',
          data: {'received': received},
          options: _auth,
        );
      });
}

final disputesApiProvider = Provider<DisputesApi>(
  (ref) => DioDisputesApi(ref.watch(dioProvider)),
);

/// Pemilih bukti dari galeri (diganti di tes).
abstract class EvidencePicker {
  Future<EvidenceFile?> pick();
}

class GalleryEvidencePicker implements EvidencePicker {
  final _picker = ImagePicker();
  @override
  Future<EvidenceFile?> pick() async {
    final x = await _picker.pickImage(source: ImageSource.gallery);
    if (x == null) return null;
    final lower = x.name.toLowerCase();
    final mime = lower.endsWith('.png')
        ? 'image/png'
        : lower.endsWith('.webp')
        ? 'image/webp'
        : 'image/jpeg';
    return EvidenceFile(name: x.name, mime: mime, bytes: await x.readAsBytes());
  }
}

final evidencePickerProvider = Provider<EvidencePicker>(
  (_) => GalleryEvidencePicker(),
);

/// Kunci idempotensi per pengajuan (diganti di tes).
final idempotencyKeyProvider = Provider<String Function()>(
  (_) =>
      () => const Uuid().v4(),
);

/// Jeda antar percobaan ulang unggah (diganti di tes).
final uploadRetryDelayProvider = Provider<Duration>(
  (_) => const Duration(seconds: 3),
);
