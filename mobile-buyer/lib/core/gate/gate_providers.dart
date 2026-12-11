import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../network/error_mapper.dart';
import '../providers.dart';

/// Status persetujuan versi ToS/Privasi (PRV-01).
class ConsentInfo {
  const ConsentInfo({
    required this.required,
    required this.tosVersion,
    required this.privacyVersion,
    required this.tosAccepted,
    required this.privacyAccepted,
  });

  factory ConsentInfo.fromJson(Map<String, dynamic> j) => ConsentInfo(
    required: j['required'] == true,
    tosVersion: '${(j['tos'] as Map)['current']}',
    privacyVersion: '${(j['privacy'] as Map)['current']}',
    tosAccepted: '${(j['tos'] as Map)['accepted']}',
    privacyAccepted: '${(j['privacy'] as Map)['accepted']}',
  );

  final bool required;
  final String tosVersion;
  final String privacyVersion;
  final String tosAccepted;
  final String privacyAccepted;
}

abstract class GateApi {
  /// Versi minimum aplikasi ini dari `/public/config` (publik, tidak kena 426).
  Future<String?> minVersion();
  Future<ConsentInfo> consents();
  Future<void> accept(String kind, String version);
}

class DioGateApi implements GateApi {
  DioGateApi(this._dio, this._appKey);
  final Dio _dio;

  /// `buyer` atau `seller` (kunci di `min_app_version`).
  final String _appKey;
  static final _auth = Options(extra: {'auth': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  @override
  Future<String?> minVersion() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>('/public/config');
    final m = (r.data!['data'] as Map)['min_app_version'] as Map?;
    return m?[_appKey] as String?;
  });

  @override
  Future<ConsentInfo> consents() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/me/consents',
      options: _auth,
    );
    return ConsentInfo.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> accept(String kind, String version) => _guard(() async {
    await _dio.post<void>(
      '/me/consents',
      data: {'kind': kind, 'version': version},
      options: _auth,
    );
  });
}

final gateApiProvider = Provider<GateApi>(
  (ref) => DioGateApi(ref.watch(dioProvider), 'buyer'),
);

class GateState {
  const GateState({this.forceUpdate = false, this.consentRequired = false});
  final bool forceUpdate;
  final bool consentRequired;
  GateState copyWith({bool? forceUpdate, bool? consentRequired}) => GateState(
    forceUpdate: forceUpdate ?? this.forceUpdate,
    consentRequired: consentRequired ?? this.consentRequired,
  );
}

/// Status gerbang tingkat aplikasi. Force-update permanen sampai app dibuka ulang dengan versi baru.
class GateNotifier extends Notifier<GateState> {
  @override
  GateState build() => const GateState();
  void requireUpdate() => state = state.copyWith(forceUpdate: true);
  void setConsentRequired(bool v) => state = state.copyWith(consentRequired: v);
}

final gateProvider = NotifierProvider<GateNotifier, GateState>(
  GateNotifier.new,
);
