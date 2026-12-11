import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';

class Profile {
  const Profile({
    required this.fullName,
    required this.phone,
    required this.waNotify,
  });
  factory Profile.fromJson(Map<String, dynamic> j) => Profile(
    fullName: j['full_name'] as String,
    phone: j['phone'] as String,
    waNotify: j['wa_notify'] == true,
  );
  final String fullName;
  final String phone;
  final bool waNotify;
}

abstract class ProfileApi {
  Future<Profile> get();
  Future<void> saveName(String fullName);
  Future<void> setWaNotify(bool value);

  /// Minta ekspor data pribadi (PRV-02); berkas diberi tahu lewat notifikasi.
  Future<void> requestExport();

  /// Kontak DPO dari `/public/config` (kosong bila belum diisi).
  Future<String> dpoContact();
}

class DioProfileApi implements ProfileApi {
  DioProfileApi(this._dio);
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
  Future<Profile> get() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/buyer/profile',
      options: _auth,
    );
    return Profile.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> saveName(String fullName) => _guard(() async {
    await _dio.put<void>(
      '/buyer/profile',
      data: {'full_name': fullName},
      options: _auth,
    );
  });

  @override
  Future<void> setWaNotify(bool value) => _guard(() async {
    await _dio.put<void>(
      '/buyer/notification-preferences',
      data: {'wa_notify': value},
      options: _auth,
    );
  });

  @override
  Future<void> requestExport() => _guard(() async {
    await _dio.post<void>('/me/export', options: _auth);
  });

  @override
  Future<String> dpoContact() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>('/public/config');
    return ((r.data!['data'] as Map)['dpo_contact'] as String?) ?? '';
  });
}

final profileApiProvider = Provider<ProfileApi>(
  (ref) => DioProfileApi(ref.watch(dioProvider)),
);
