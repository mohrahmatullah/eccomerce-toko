import 'package:flutter/services.dart';

/// Deteksi lokasi palsu (SEC-10): `Location.isMock` (API 31+) / `isFromMockProvider` (API 18-30)
/// dibaca `MockLocationChannel.kt`. Server tetap menilai ulang (flag klien bukan satu-satunya dasar, SEC-15).
class MockDetector {
  MockDetector({MethodChannel? channel, bool? forceMock})
    : _channel = channel ?? const MethodChannel(channelName),
      _forceMock = forceMock ?? forceMockFlag;

  static const channelName = 'com.daridanke/mock_location';

  /// Override debug (`--dart-define=FORCE_MOCK_FLAG=true`); hanya flavor `dev` memakainya.
  static const forceMockFlag = bool.fromEnvironment('FORCE_MOCK_FLAG');

  final MethodChannel _channel;
  final bool _forceMock;

  /// True bila fix terakhir berasal dari penyedia palsu. Kanal tidak ada -> false (server tetap memeriksa).
  Future<bool> isMock() async {
    if (_forceMock) return true;
    try {
      return await _channel.invokeMethod<bool>('isMock') ?? false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  /// Perangkat punya penyedia lokasi? Kanal tidak ada -> true (jangan mengunci pengguna tanpa bukti).
  Future<bool> hasProvider() async {
    try {
      return await _channel.invokeMethod<bool>('hasProvider') ?? true;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return true;
    }
  }

  /// Sinyal informatif (SEC-11); tidak pernah menjadi satu-satunya dasar blokir.
  Future<Map<String, bool>> clientSignals() async {
    try {
      final raw = await _channel.invokeMapMethod<String, bool>('signals');
      return raw ?? const {};
    } on MissingPluginException {
      return const {};
    } on PlatformException {
      return const {};
    }
  }
}
