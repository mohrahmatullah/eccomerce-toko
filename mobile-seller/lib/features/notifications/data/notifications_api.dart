import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/notification_models.dart';

abstract class NotificationsApi {
  Future<List<NotificationRow>> list();
  Future<void> markRead(String id);
}

class DioNotificationsApi implements NotificationsApi {
  DioNotificationsApi(this._dio);
  final Dio _dio;
  static final _auth = Options(extra: {'auth': true});

  @override
  Future<List<NotificationRow>> list() async {
    try {
      final r = await _dio.get<Map<String, dynamic>>(
        '/seller/notifications',
        options: _auth,
      );
      return [
        for (final j in r.data!['data'] as List)
          NotificationRow.fromJson(j as Map<String, dynamic>),
      ];
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  @override
  Future<void> markRead(String id) async {
    try {
      await _dio.post<void>('/seller/notifications/$id/read', options: _auth);
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }
}

final notificationsApiProvider = Provider<NotificationsApi>(
  (ref) => DioNotificationsApi(ref.watch(dioProvider)),
);

/// Pilihan nada notifikasi; disimpan lokal di SecureStore (tidak di server).
const soundChoices = {'default': 'Bawaan', 'bell': 'Lonceng', 'off': 'Senyap'};
const soundKey = 'ddk_notif_sound';
