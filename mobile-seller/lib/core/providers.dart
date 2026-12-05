import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'config/env.dart';
import 'network/dio_client.dart';
import 'storage/secure_storage.dart';

final secureStoreProvider = Provider<SecureStore>((_) => KeystoreSecureStore());

/// Naik tiap kali refresh token gagal (sesi habis); fitur auth mendengarkan dan keluar.
class SessionExpiredNotifier extends Notifier<int> {
  @override
  int build() => 0;
  void signal() => state++;
}

final sessionExpiredProvider = NotifierProvider<SessionExpiredNotifier, int>(
  SessionExpiredNotifier.new,
);

final dioProvider = Provider<Dio>((ref) {
  return buildDio(
    baseUrl: Env.requireApiBaseUrl(),
    store: ref.watch(secureStoreProvider),
    refreshPath: '/auth/seller/refresh',
    onSessionExpired: () => ref.read(sessionExpiredProvider.notifier).signal(),
  );
});
