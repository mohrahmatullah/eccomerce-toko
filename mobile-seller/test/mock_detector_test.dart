import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/location/mock_detector.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const ch = MethodChannel(MockDetector.channelName);
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;

  tearDown(() => messenger.setMockMethodCallHandler(ch, null));

  test('N07: FORCE_MOCK_FLAG memaksa true tanpa memanggil kanal', () async {
    expect(await MockDetector(forceMock: true).isMock(), isTrue);
  });

  test('membaca isMock dari kanal native', () async {
    messenger.setMockMethodCallHandler(
      ch,
      (call) async => call.method == 'isMock',
    );
    expect(await MockDetector(forceMock: false).isMock(), isTrue);
  });

  test('kanal tidak ada atau galat -> false (server tetap menilai)', () async {
    expect(await MockDetector(forceMock: false).isMock(), isFalse);
    messenger.setMockMethodCallHandler(ch, (call) async {
      throw PlatformException(code: 'X');
    });
    expect(await MockDetector(forceMock: false).isMock(), isFalse);
  });

  test('C07: sinyal klien informatif (emulator)', () async {
    messenger.setMockMethodCallHandler(
      ch,
      (call) async => {'emulator': true, 'root': false},
    );
    final s = await MockDetector(forceMock: false).clientSignals();
    expect(s['emulator'], isTrue);
    expect(s['root'], isFalse);
  });
}
