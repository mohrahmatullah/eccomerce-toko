import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:buyer/app.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';

import '../../support/discovery_fakes.dart';
import '../../support/location_fakes.dart';

import '../../support/auth_fakes.dart';
import '../../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);
Finder input(String id) =>
    find.descendant(of: byId(id), matching: find.byType(TextField));

Future<void> pumpApp(
  WidgetTester tester,
  FakeAuthRepository repo, {
  Size size = const Size(360, 800),
  double textScale = 1.0,
}) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = size;
  tester.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
        discoveryApiProvider.overrideWithValue(EmptyDiscoveryApi()),
        authRepositoryProvider.overrideWithValue(repo),
        secureStoreProvider.overrideWithValue(MemStore()),
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> type(WidgetTester tester, String id, String text) async {
  await tester.ensureVisible(byId(id));
  await tester.pump();
  await tester.enterText(input(id), text);
  await tester.pump();
}

Future<void> tapId(WidgetTester tester, String id) async {
  await tester.ensureVisible(byId(id));
  await tester.pump();
  await tester.tap(byId(id));
  await tester.pumpAndSettle();
}

Future<void> toLogin(WidgetTester tester) async {}

Future<void> toRegister(WidgetTester tester) async {
  await tapId(tester, 'auth_go_register_button');
}

Future<void> fillValidRegister(WidgetTester tester) async {
  await type(tester, 'auth_name_input', 'Budi Uji');
  await type(tester, 'auth_phone_input', '081234567890');
  await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
  await tapId(tester, 'auth_tos_checkbox');
}

bool buttonEnabled(WidgetTester tester, String id) =>
    tester
        .widget<FilledButton>(
          find.descendant(of: byId(id), matching: find.byType(FilledButton)),
        )
        .onPressed !=
    null;

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('C01: login memuat merek dan tombol lihat password', (
    tester,
  ) async {
    await pumpApp(tester, FakeAuthRepository());
    await toLogin(tester);
    expect(byId('auth_brand'), findsOneWidget);
    expect(byId('auth_phone_input'), findsOneWidget);
    TextField pw() => tester.widget<TextField>(input('auth_password_input'));
    expect(pw().obscureText, isTrue);
    await tapId(tester, 'auth_password_input_toggle');
    expect(pw().obscureText, isFalse);
    await tapId(tester, 'auth_password_input_toggle');
    expect(pw().obscureText, isTrue);
  });

  testWidgets(
    'E01: login gagal menampilkan spanduk galat dan menyimpan isian',
    (tester) async {
      final repo = FakeAuthRepository()
        ..loginError = apiError(
          401,
          'INVALID_CREDENTIALS',
          'Nomor atau password salah.',
        );
      await pumpApp(tester, repo);
      await toLogin(tester);
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'salah-salah');
      await tapId(tester, 'auth_submit_button');
      expect(find.text('Nomor atau password salah.'), findsOneWidget);
      expect(byId('auth_error_text'), findsOneWidget);
      expect(find.byIcon(Icons.error_outline), findsOneWidget);
      expect(
        tester.widget<TextField>(input('auth_phone_input')).controller!.text,
        '081234567890',
      );
      expect(byId('home_buyer'), findsNothing);
    },
  );

  testWidgets(
    'E02: data belum valid menonaktifkan tombol dan memberi petunjuk',
    (tester) async {
      await pumpApp(tester, FakeAuthRepository());
      await toLogin(tester);
      await toRegister(tester);
      expect(buttonEnabled(tester, 'auth_request_otp_button'), isFalse);
      await type(tester, 'auth_name_input', 'B');
      await type(tester, 'auth_phone_input', '12345');
      await type(tester, 'auth_password_input', 'pendek');
      expect(find.text('Nama 2-60 karakter.'), findsOneWidget);
      expect(
        find.text('Gunakan nomor WhatsApp, contoh 081234567890.'),
        findsOneWidget,
      );
      expect(find.text('Password 8-128 karakter.'), findsOneWidget);
      expect(buttonEnabled(tester, 'auth_request_otp_button'), isFalse);
      await fillValidRegister(tester);
      await type(tester, 'auth_name_input', 'Budi Uji');
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      expect(find.text('Nama 2-60 karakter.'), findsNothing);
      expect(buttonEnabled(tester, 'auth_request_otp_button'), isTrue);
    },
  );

  testWidgets('N01: kirim ulang OTP berhitung mundur lalu aktif', (
    tester,
  ) async {
    final repo = FakeAuthRepository();
    await pumpApp(tester, repo);
    await toLogin(tester);
    await toRegister(tester);
    await fillValidRegister(tester);
    await tapId(tester, 'auth_request_otp_button');
    expect(repo.calls, ['requestOtp:register:081234567890']);
    expect(byId('auth_otp_input'), findsOneWidget);
    expect(find.text('Langkah 2 dari 2'), findsOneWidget);
    OutlinedButton resend() => tester.widget<OutlinedButton>(
      find.descendant(
        of: byId('auth_resend_button'),
        matching: find.byType(OutlinedButton),
      ),
    );
    expect(resend().onPressed, isNull);
    expect(find.textContaining('Kirim ulang kode ('), findsOneWidget);
    await tester.pump(const Duration(seconds: 120));
    expect(resend().onPressed, isNotNull);
    expect(find.text('Kirim ulang kode'), findsOneWidget);
  });

  testWidgets('C02: daftar lalu OTP benar membuka home_buyer', (tester) async {
    final repo = FakeAuthRepository();
    await pumpApp(tester, repo);
    await toLogin(tester);
    await toRegister(tester);
    expect(find.text('Langkah 1 dari 2'), findsOneWidget);
    await fillValidRegister(tester);
    await tapId(tester, 'auth_request_otp_button');
    await type(tester, 'auth_otp_input', '123456');
    await tapId(tester, 'auth_submit_button');
    expect(byId('home_buyer'), findsOneWidget);
  });

  testWidgets('C03: lupa password menampilkan OTP dan password baru', (
    tester,
  ) async {
    final repo = FakeAuthRepository();
    await pumpApp(tester, repo);
    await toLogin(tester);
    await tapId(tester, 'auth_go_forgot_button');
    expect(byId('auth_brand'), findsOneWidget);
    await type(tester, 'auth_phone_input', '081234567890');
    await tapId(tester, 'auth_submit_button');
    expect(byId('auth_otp_input'), findsOneWidget);
    expect(byId('auth_new_password_input'), findsOneWidget);
    expect(
      tester.widget<TextField>(input('auth_phone_input')).enabled,
      isFalse,
    );
  });

  for (final (name, size, scale) in [
    ('320x568 skala 1,3', const Size(320, 568), 1.3),
    ('tablet 800x1280', const Size(800, 1280), 1.0),
  ]) {
    testWidgets('C04: semua layar auth tanpa overflow pada $name', (
      tester,
    ) async {
      await pumpApp(tester, FakeAuthRepository(), size: size, textScale: scale);
      await toLogin(tester);
      expect(tester.takeException(), isNull);
      expect(byId('auth_brand'), findsOneWidget);
      await tapId(tester, 'auth_go_forgot_button');
      expect(tester.takeException(), isNull);
      await tapId(tester, 'auth_back_button');
      await toRegister(tester);
      expect(tester.takeException(), isNull);
      await fillValidRegister(tester);
      await tapId(tester, 'auth_request_otp_button');
      expect(tester.takeException(), isNull);
      expect(byId('auth_otp_input'), findsOneWidget);
      if (size.width > 640) {
        final card = tester.getSize(find.byType(Card).first);
        expect(card.width, lessThanOrEqualTo(640));
      }
    });
  }
}
