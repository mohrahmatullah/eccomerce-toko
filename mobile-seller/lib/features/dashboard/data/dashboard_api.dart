import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/dashboard_models.dart';

abstract class DashboardApi {
  Future<Dashboard> load(String period);
}

class DioDashboardApi implements DashboardApi {
  DioDashboardApi(this._dio);
  final Dio _dio;

  @override
  Future<Dashboard> load(String period) async {
    try {
      final r = await _dio.get<Map<String, dynamic>>(
        '/seller/dashboard',
        queryParameters: {'period': period},
        options: Options(extra: {'auth': true}),
      );
      return Dashboard.fromJson(r.data!['data'] as Map<String, dynamic>);
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }
}

final dashboardApiProvider = Provider<DashboardApi>(
  (ref) => DioDashboardApi(ref.watch(dioProvider)),
);
