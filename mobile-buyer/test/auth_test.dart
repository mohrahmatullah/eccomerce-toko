import 'package:buyer/app.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/features/profile/data/profile_api.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:buyer/features/discovery/data/discovery_api.dart';

import 'support/auth_fakes.dart';
import 'support/discovery_fakes.dart';
import 'support/location_fakes.dart';
import 'support/gate_fakes.dart';

class _StubProfileApi implements ProfileApi {
  @override
  Future<Profile> get() async => const Profile(
    fullName: 'Budi Uji',
    phone: '+6281234567890',
    waNotify: false,
  );

  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

Finder byId(String id) => find.bySemanticsIdentifier(id);
Finder input(String id) =>
    find.descendant(of: byId(id), matching: find.byType(TextField));

Future<void> pumpApp(
  WidgetTester tester,
  FakeAuthRepository repo, {
  MemStore? store,
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
        authRepositoryProvider.overrideWithValue(repo),
        secureStoreProvider.overrideWithValue(store ?? MemStore()),
        discoveryApiProvider.overrideWithValue(EmptyDiscoveryApi()),
        // push tidak diuji di sini (butuh Firebase/Dio nyata)
        pushLifecycleProvider.overrideWith((ref) {}),
        profileApiProvider.overrideWithValue(_StubProfileApi()),
      ],
      child: const App(),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> type(WidgetTester tester, String id, String text) async {
  await tester.enterText(input(id), text);
  await tester.pump();
}

Future<void> tapId(WidgetTester tester, String id) async {
  await tester.ensureVisible(byId(id));
  await tester.tap(byId(id));
  await tester.pumpAndSettle();
}

String errorText(WidgetTester tester) => tester
    .widget<Text>(
      find.descendant(of: byId('auth_error_text'), matching: find.byType(Text)),
    )
    .data!;

bool enabled(WidgetTester tester, String id) {
  final button = find.descendant(
    of: byId(id),
    matching: find.byWidgetPredicate((w) => w is ButtonStyleButton),
  );
  return tester.widget<ButtonStyleButton>(button).onPressed != null;
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  group('login', () {
    testWidgets('tanpa sesi, aplikasi membuka buyer_login (bukan home)', (
      tester,
    ) async {
      await pumpApp(tester, FakeAuthRepository());
      expect(byId('auth_submit_button'), findsOneWidget);
      expect(byId('home_buyer'), findsNothing);
    });

    testWidgets('login berhasil membuka home_buyer', (tester) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(byId('home_buyer'), findsOneWidget);
      expect(repo.lastLogin, {
        'phone': '081234567890',
        'password': 'Uji-Pass-2026!',
        'otp': null,
      });
    });

    testWidgets('ROLE_MISMATCH tampil di auth_error_text dan tetap di login', (
      tester,
    ) async {
      final repo = FakeAuthRepository()
        ..loginError = apiError(
          403,
          'ROLE_MISMATCH',
          'Akun ini bukan akun pembeli.',
        );
      await pumpApp(tester, repo);
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(errorText(tester), 'Akun ini bukan akun pembeli.');
      expect(byId('home_buyer'), findsNothing);
      expect(byId('auth_submit_button'), findsOneWidget);
    });

    testWidgets('perangkat baru meminta OTP lalu masuk', (tester) async {
      final repo = FakeAuthRepository()..loginNeedsOtp = true;
      await pumpApp(tester, repo);
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      expect(byId('auth_otp_input'), findsNothing);
      await tapId(tester, 'auth_submit_button');
      expect(byId('auth_otp_input'), findsOneWidget);
      await type(tester, 'auth_otp_input', '123456');
      await tapId(tester, 'auth_submit_button');
      expect(byId('home_buyer'), findsOneWidget);
      expect(repo.calls, ['login:-', 'login:123456']);
    });

    testWidgets('akun terkunci menampilkan pesan server', (tester) async {
      final repo = FakeAuthRepository()
        ..loginError = apiError(
          423,
          'ACCOUNT_LOCKED',
          'Akun dikunci sementara. Coba lagi 15 menit.',
        );
      await pumpApp(tester, repo);
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'salah');
      await tapId(tester, 'auth_submit_button');
      expect(errorText(tester), 'Akun dikunci sementara. Coba lagi 15 menit.');
    });
  });

  group('register', () {
    Future<void> openRegister(WidgetTester tester) =>
        tapId(tester, 'auth_go_register_button');

    testWidgets(
      'tombol minta OTP nonaktif sampai data valid dan ToS dicentang',
      (tester) async {
        await pumpApp(tester, FakeAuthRepository());
        await openRegister(tester);
        expect(enabled(tester, 'auth_request_otp_button'), isFalse);
        await type(tester, 'auth_name_input', 'Budi Uji');
        await type(tester, 'auth_phone_input', '081234567890');
        await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
        expect(
          enabled(tester, 'auth_request_otp_button'),
          isFalse,
          reason: 'ToS belum dicentang',
        );
        await tapId(tester, 'auth_tos_checkbox');
        expect(enabled(tester, 'auth_request_otp_button'), isTrue);
      },
    );

    testWidgets('journey 1: daftar, OTP, lalu home_buyer', (tester) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await openRegister(tester);
      await type(tester, 'auth_name_input', 'Budi Uji');
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      await tapId(tester, 'auth_tos_checkbox');
      await tapId(tester, 'auth_request_otp_button');
      expect(repo.calls, ['requestOtp:register:081234567890']);
      expect(byId('auth_otp_input'), findsOneWidget);

      await type(tester, 'auth_otp_input', '123456');
      await tapId(tester, 'auth_submit_button');
      expect(byId('home_buyer'), findsOneWidget);
      expect(repo.lastRegister, {
        'phone': '081234567890',
        'otp': '123456',
        'name': 'Budi Uji',
        'password': 'Uji-Pass-2026!',
        'tos': true,
      });
    });

    testWidgets('OTP salah tampil di auth_error_text dan tetap di layar OTP', (
      tester,
    ) async {
      final repo = FakeAuthRepository()
        ..registerError = apiError(422, 'OTP_INVALID', 'Kode OTP salah.');
      await pumpApp(tester, repo);
      await openRegister(tester);
      await type(tester, 'auth_name_input', 'Budi Uji');
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      await tapId(tester, 'auth_tos_checkbox');
      await tapId(tester, 'auth_request_otp_button');
      await type(tester, 'auth_otp_input', '000000');
      await tapId(tester, 'auth_submit_button');
      expect(errorText(tester), 'Kode OTP salah.');
      expect(byId('home_buyer'), findsNothing);
    });

    testWidgets('kirim ulang OTP menunggu cooldown dari server', (
      tester,
    ) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await openRegister(tester);
      await type(tester, 'auth_name_input', 'Budi Uji');
      await type(tester, 'auth_phone_input', '081234567890');
      await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
      await tapId(tester, 'auth_tos_checkbox');
      await tapId(tester, 'auth_request_otp_button');

      expect(enabled(tester, 'auth_resend_button'), isFalse);
      await tester.pump(const Duration(seconds: 61));
      expect(enabled(tester, 'auth_resend_button'), isTrue);
      await tapId(tester, 'auth_resend_button');
      expect(repo.calls.where((c) => c.startsWith('requestOtp')).length, 2);
      expect(
        enabled(tester, 'auth_resend_button'),
        isFalse,
        reason: 'cooldown dimulai lagi',
      );
    });
  });

  group('lupa password', () {
    testWidgets('minta kode, ganti password, kembali ke login', (tester) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await tapId(tester, 'auth_go_forgot_button');
      expect(byId('auth_new_password_input'), findsNothing);

      await type(tester, 'auth_phone_input', '081234567890');
      await tapId(tester, 'auth_submit_button');
      expect(repo.calls, ['requestOtp:resetPassword:081234567890']);

      await type(tester, 'auth_otp_input', '123456');
      await type(tester, 'auth_new_password_input', 'Password-Baru-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(repo.calls.last, 'reset:123456');
      expect(
        byId('auth_password_input'),
        findsOneWidget,
        reason: 'kembali ke buyer_login',
      );
    });

    testWidgets('OTP salah saat reset tampil di auth_error_text', (
      tester,
    ) async {
      final repo = FakeAuthRepository()
        ..resetError = apiError(422, 'OTP_INVALID', 'Kode OTP salah.');
      await pumpApp(tester, repo);
      await tapId(tester, 'auth_go_forgot_button');
      await type(tester, 'auth_phone_input', '081234567890');
      await tapId(tester, 'auth_submit_button');
      await type(tester, 'auth_otp_input', '000000');
      await type(tester, 'auth_new_password_input', 'Password-Baru-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(errorText(tester), 'Kode OTP salah.');
    });
  });

  group('sesi', () {
    testWidgets('sesi tersimpan langsung membuka home_buyer', (tester) async {
      final repo = FakeAuthRepository()..restored = buyerSession;
      await pumpApp(tester, repo);
      expect(byId('home_buyer'), findsOneWidget);
    });

    testWidgets('keluar kembali ke login', (tester) async {
      tester.view.devicePixelRatio = 1.0;
      tester.view.physicalSize = const Size(800, 1600);
      addTearDown(tester.view.reset);
      final repo = FakeAuthRepository()..restored = buyerSession;
      await pumpApp(tester, repo);
      await tapId(tester, 'home_profile_button');
      await tapId(tester, 'auth_logout_button');
      expect(repo.calls, ['logout']);
      expect(byId('home_buyer'), findsNothing);
      expect(byId('auth_submit_button'), findsOneWidget);
    });

    testWidgets('refresh token gagal (sesi habis) mengembalikan ke login', (
      tester,
    ) async {
      final repo = FakeAuthRepository()..restored = buyerSession;
      await pumpApp(tester, repo);
      expect(byId('home_buyer'), findsOneWidget);
      ProviderScope.containerOf(tester.element(find.byType(App)))
          .read(sessionExpiredProvider.notifier)
          .signal();
      await tester.pumpAndSettle();
      expect(byId('home_buyer'), findsNothing);
      expect(byId('auth_submit_button'), findsOneWidget);
    });
  });
}
