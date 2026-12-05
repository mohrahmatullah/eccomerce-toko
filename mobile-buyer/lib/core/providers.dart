import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'config/env.dart';
import 'network/dio_client.dart';
import 'storage/secure_storage.dart';

final secureStoreProvider = Provider<SecureStore>((_) => KeystoreSecureStore());

final dioProvider = Provider<Dio>((ref) {
  final store = ref.watch(secureStoreProvider);
  return buildDio(
    baseUrl: Env.requireApiBaseUrl(),
    deviceId: () => deviceId(store),
  );
});
