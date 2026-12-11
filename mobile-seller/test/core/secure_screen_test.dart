import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/platform/secure_screen.dart';

// hardening-release-C21 (sisi Dart): kanal dipanggil enable/disable; tanpa kanal tidak melempar.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('enable dan disable memanggil kanal FLAG_SECURE', () async {
    const channel = MethodChannel('com.daridanke/secure_screen');
    final calls = <String>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
          calls.add(call.method);
          return null;
        });
    addTearDown(
      () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, null),
    );
    const s = SecureScreen();
    await s.enable();
    await s.disable();
    expect(calls, ['enable', 'disable']);
  });

  test('tanpa kanal tidak melempar', () async {
    await const SecureScreen().enable();
  });
}
