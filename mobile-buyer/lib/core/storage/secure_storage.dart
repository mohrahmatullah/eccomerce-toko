import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:uuid/uuid.dart';

/// Penyimpanan kunci-nilai aman (Android Keystore). Token sesi dan id perangkat hanya di sini.
abstract interface class SecureStore {
  Future<String?> read(String key);
  Future<void> write(String key, String value);
  Future<void> delete(String key);
}

class KeystoreSecureStore implements SecureStore {
  KeystoreSecureStore([FlutterSecureStorage? storage])
    : _s = storage ?? const FlutterSecureStorage();
  final FlutterSecureStorage _s;

  @override
  Future<String?> read(String key) => _s.read(key: key);
  @override
  Future<void> write(String key, String value) =>
      _s.write(key: key, value: value);
  @override
  Future<void> delete(String key) => _s.delete(key: key);
}

const deviceIdKey = 'ddk_device_id';
const accessTokenKey = 'ddk_access_token';
const refreshTokenKey = 'ddk_refresh_token';
const userKey = 'ddk_user';

/// UUID perangkat, dibuat sekali lalu stabil (header `X-Device-Id`).
Future<String> deviceId(SecureStore store) async {
  final existing = await store.read(deviceIdKey);
  if (existing != null && existing.isNotEmpty) return existing;
  final id = const Uuid().v4();
  await store.write(deviceIdKey, id);
  return id;
}
