import 'package:flutter/services.dart';

/// `FLAG_SECURE` lewat kanal Android (SEC-40): layar KYC tidak dapat ditangkap atau muncul di recent apps.
/// Di platform/tes tanpa kanal dilewati diam-diam.
class SecureScreen {
  const SecureScreen([MethodChannel? channel])
    : _channel = channel ?? const MethodChannel('com.daridanke/secure_screen');
  final MethodChannel _channel;

  Future<void> enable() => _call('enable');
  Future<void> disable() => _call('disable');

  Future<void> _call(String m) async {
    try {
      await _channel.invokeMethod<void>(m);
    } on MissingPluginException {
      // tes/platform lain
    } on PlatformException {
      // jangan blokir layar KYC
    }
  }
}
