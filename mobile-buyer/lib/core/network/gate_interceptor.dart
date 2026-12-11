import 'package:dio/dio.dart';

/// Mengubah galat gerbang menjadi sinyal UI: `426 APP_UPGRADE_REQUIRED` dan `403 CONSENT_REQUIRED`.
/// Galat tetap diteruskan agar pemanggil tidak mengira permintaan berhasil.
class GateInterceptor extends Interceptor {
  GateInterceptor({required this.onUpgradeRequired, this.onConsentRequired});

  final void Function() onUpgradeRequired;
  final void Function()? onConsentRequired;

  @override
  void onError(DioException err, ErrorInterceptorHandler handler) {
    final res = err.response;
    final data = res?.data;
    final code = data is Map && data['error'] is Map
        ? (data['error'] as Map)['code']
        : null;
    if (res?.statusCode == 426 || code == 'APP_UPGRADE_REQUIRED') {
      onUpgradeRequired();
    } else if (code == 'CONSENT_REQUIRED') {
      onConsentRequired?.call();
    }
    handler.next(err);
  }
}
