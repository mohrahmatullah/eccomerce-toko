import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'config/env.dart';
import 'gate/gate_providers.dart';
import 'integrity/integrity_interceptor.dart';
import 'integrity/play_integrity_service.dart';
import 'network/cert_pinning.dart';
import 'network/dio_client.dart';
import 'network/gate_interceptor.dart';
import 'network/insecure_connection.dart';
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

/// Id pengguna dari sesi tersimpan (bagian nonce integritas); kosong bila belum masuk.
Future<String> _sessionUserId(SecureStore store) async {
  final raw = await store.read(userKey);
  if (raw == null) return '';
  try {
    return (jsonDecode(raw) as Map<String, dynamic>)['id']?.toString() ?? '';
  } on FormatException {
    return '';
  }
}

/// Debug (flavor dev) memakai token uji tetap; rilis memakai Play Integrity (dihubungkan saat deploy, tasks 8.2).
final integrityProvider = Provider<IntegrityTokenProvider>(
  (_) => kDebugMode
      ? const StubIntegrityTokenProvider()
      : const _NoIntegrityProvider(),
);

class _NoIntegrityProvider implements IntegrityTokenProvider {
  const _NoIntegrityProvider();
  @override
  Future<String?> token({required String nonce}) async => null;
}

final dioProvider = Provider<Dio>((ref) {
  final store = ref.watch(secureStoreProvider);
  final dio = buildDio(
    baseUrl: Env.requireApiBaseUrl(),
    store: store,
    refreshPath: '/auth/buyer/refresh',
    onSessionExpired: () => ref.read(sessionExpiredProvider.notifier).signal(),
    pinning: CertPinning.fromEnv(),
    onInsecure: () => ref.read(insecureConnectionProvider.notifier).flag(),
  );
  dio.interceptors.add(
    GateInterceptor(
      onUpgradeRequired: () => ref.read(gateProvider.notifier).requireUpdate(),
      onConsentRequired: () =>
          ref.read(gateProvider.notifier).setConsentRequired(true),
    ),
  );
  dio.interceptors.add(
    IntegrityInterceptor(
      provider: ref.watch(integrityProvider),
      userId: () => _sessionUserId(store),
    ),
  );
  return dio;
});
