import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../network/error_mapper.dart';
import '../providers.dart';

abstract class GateApi {
  /// Versi minimum APK Penjual dari `/public/config` (publik, tidak kena 426).
  Future<String?> minVersion();
}

class DioGateApi implements GateApi {
  DioGateApi(this._dio);
  final Dio _dio;

  @override
  Future<String?> minVersion() async {
    try {
      final r = await _dio.get<Map<String, dynamic>>('/public/config');
      final m = (r.data!['data'] as Map)['min_app_version'] as Map?;
      return m?['seller'] as String?;
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }
}

final gateApiProvider = Provider<GateApi>(
  (ref) => DioGateApi(ref.watch(dioProvider)),
);

/// `true` setelah versi app terbukti di bawah minimum (pemeriksaan awal atau respons 426).
class ForceUpdateNotifier extends Notifier<bool> {
  @override
  bool build() => false;
  void require() => state = true;
}

final forceUpdateProvider = NotifierProvider<ForceUpdateNotifier, bool>(
  ForceUpdateNotifier.new,
);
