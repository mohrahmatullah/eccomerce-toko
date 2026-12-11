import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// `true` setelah koneksi ditolak karena sertifikat tidak cocok dengan pin (proxy MITM, SEC-40).
/// Tidak pernah kembali `false` dalam satu proses: aplikasi harus dibuka ulang di jaringan tepercaya.
class InsecureConnectionNotifier extends Notifier<bool> {
  @override
  bool build() => false;
  void flag() => state = true;
}

final insecureConnectionProvider =
    NotifierProvider<InsecureConnectionNotifier, bool>(
      InsecureConnectionNotifier.new,
    );

/// Menandai pelanggaran pinning dari `DioExceptionType.badCertificate`.
class InsecureConnectionInterceptor extends Interceptor {
  InsecureConnectionInterceptor(this.onInsecure);
  final void Function() onInsecure;

  @override
  void onError(DioException err, ErrorInterceptorHandler handler) {
    if (err.type == DioExceptionType.badCertificate) onInsecure();
    handler.next(err);
  }
}
