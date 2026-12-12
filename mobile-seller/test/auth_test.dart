import 'package:seller/core/gate/gate_providers.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/app.dart';
import 'package:seller/core/push/push_providers.dart';
import 'package:seller/core/providers.dart';
import 'package:seller/features/auth/presentation/auth_providers.dart';

import 'support/auth_fakes.dart';
import 'support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);
Finder input(String id) =>
    find.descendant(of: byId(id), matching: find.byType(TextField));

Future<void> pumpApp(WidgetTester tester, FakeAuthRepository repo) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        authRepositoryProvider.overrideWithValue(repo),
        secureStoreProvider.overrideWithValue(MemStore()),
        // push tidak diuji di sini (butuh Firebase/Dio nyata)
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
    ),
  );
  await tester.pumpAndSettle();
  // Tanpa sesi, penjual mendarat di layar sambutan; lanjut ke login.
  if (byId('landing_hero').evaluate().isNotEmpty) {
    await tester.tap(byId('landing_cta_login'));
    await tester.pumpAndSettle();
  }
}

Future<void> type(WidgetTester tester, String id, String text) async {
  await tester.enterText(input(id), text);
  await tester.pump();
}

Future<void> tapFinder(WidgetTester tester, Finder f) async {
  await tester.ensureVisible(f);
  await tester.tap(f);
  await tester.pumpAndSettle();
}

Future<void> tapId(WidgetTester tester, String id) =>
    tapFinder(tester, byId(id));

String errorText(WidgetTester tester) => tester
    .widget<Text>(
      find.descendant(of: byId('auth_error_text'), matching: find.byType(Text)),
    )
    .data!;

Future<void> signIn(WidgetTester tester) async {
  await type(tester, 'auth_phone_input', '081234567891');
  await type(tester, 'auth_password_input', 'Uji-Pass-2026!');
  await tapId(tester, 'auth_submit_button');
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  group('login', () {
    testWidgets('tanpa sesi, aplikasi membuka seller_login (bukan home)', (
      tester,
    ) async {
      await pumpApp(tester, FakeAuthRepository());
      expect(byId('auth_submit_button'), findsOneWidget);
      expect(byId('seller_home'), findsNothing);
    });

    testWidgets('journey 2: login membuka seller_home', (tester) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await signIn(tester);
      expect(byId('seller_home'), findsOneWidget);
      expect(repo.lastLogin, {
        'phone': '081234567891',
        'password': 'Uji-Pass-2026!',
        'otp': null,
      });
    });

    testWidgets(
      'akun pembeli ditolak: pesan di auth_error_text, tetap di login',
      (tester) async {
        final repo = FakeAuthRepository()
          ..loginError = apiError(
            403,
            'ROLE_MISMATCH',
            'Akun ini bukan akun penjual.',
          );
        await pumpApp(tester, repo);
        await signIn(tester);
        expect(errorText(tester), 'Akun ini bukan akun penjual.');
        expect(byId('seller_home'), findsNothing);
        expect(byId('auth_submit_button'), findsOneWidget);
      },
    );

    testWidgets('perangkat baru meminta OTP lalu masuk', (tester) async {
      final repo = FakeAuthRepository()..loginNeedsOtp = true;
      await pumpApp(tester, repo);
      await signIn(tester);
      expect(byId('auth_otp_input'), findsOneWidget);
      await type(tester, 'auth_otp_input', '123456');
      await tapId(tester, 'auth_submit_button');
      expect(byId('seller_home'), findsOneWidget);
      expect(repo.calls, ['login:-', 'login:123456']);
    });

    testWidgets('akun ditangguhkan menampilkan pesan server', (tester) async {
      final repo = FakeAuthRepository()
        ..loginError = apiError(403, 'ACCOUNT_SUSPENDED', 'Akun ditangguhkan.');
      await pumpApp(tester, repo);
      await signIn(tester);
      expect(errorText(tester), 'Akun ditangguhkan.');
    });

    testWidgets('akun terkunci menampilkan pesan server', (tester) async {
      final repo = FakeAuthRepository()
        ..loginError = apiError(
          423,
          'ACCOUNT_LOCKED',
          'Akun dikunci sementara. Coba lagi 15 menit.',
        );
      await pumpApp(tester, repo);
      await signIn(tester);
      expect(errorText(tester), 'Akun dikunci sementara. Coba lagi 15 menit.');
    });
  });

  group('lupa password', () {
    testWidgets('minta kode, ganti password, kembali ke login', (tester) async {
      final repo = FakeAuthRepository();
      await pumpApp(tester, repo);
      await tapId(tester, 'auth_go_forgot_button');
      expect(byId('auth_new_password_input'), findsNothing);
      await type(tester, 'auth_phone_input', '081234567891');
      await tapId(tester, 'auth_submit_button');
      expect(repo.calls, ['requestResetOtp:081234567891']);
      await type(tester, 'auth_otp_input', '123456');
      await type(tester, 'auth_new_password_input', 'Password-Baru-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(repo.calls.last, 'reset:123456');
      expect(
        byId('auth_password_input'),
        findsOneWidget,
        reason: 'kembali ke seller_login',
      );
    });

    testWidgets('OTP salah saat reset tampil di auth_error_text', (
      tester,
    ) async {
      final repo = FakeAuthRepository()
        ..resetError = apiError(422, 'OTP_INVALID', 'Kode OTP salah.');
      await pumpApp(tester, repo);
      await tapId(tester, 'auth_go_forgot_button');
      await type(tester, 'auth_phone_input', '081234567891');
      await tapId(tester, 'auth_submit_button');
      await type(tester, 'auth_otp_input', '000000');
      await type(tester, 'auth_new_password_input', 'Password-Baru-2026!');
      await tapId(tester, 'auth_submit_button');
      expect(errorText(tester), 'Kode OTP salah.');
    });
  });

  group('sesi', () {
    testWidgets('sesi tersimpan langsung membuka seller_home', (tester) async {
      final repo = FakeAuthRepository()..restored = sellerSession;
      await pumpApp(tester, repo);
      expect(byId('seller_home'), findsOneWidget);
    });

    testWidgets('rute sesi tanpa login mengarah ke login', (tester) async {
      await pumpApp(tester, FakeAuthRepository());
      expect(byId('session_list'), findsNothing);
      expect(byId('auth_submit_button'), findsOneWidget);
    });

    testWidgets('keluar kembali ke login', (tester) async {
      final repo = FakeAuthRepository()..restored = sellerSession;
      await pumpApp(tester, repo);
      await tapId(tester, 'seller_nav_account');
      await tapId(tester, 'auth_logout_button');
      expect(repo.calls, ['logout']);
      expect(byId('seller_home'), findsNothing);
      expect(byId('landing_hero'), findsOneWidget);
    });
  });

  group('seller_sessions', () {
    Future<void> openSessions(
      WidgetTester tester,
      FakeAuthRepository repo,
    ) async {
      repo.restored = sellerSession;
      await pumpApp(tester, repo);
      await tapId(tester, 'seller_nav_account');
      await tapId(tester, 'auth_go_sessions_button');
    }

    testWidgets('menampilkan sesi; sesi ini tanpa tombol cabut', (
      tester,
    ) async {
      final repo = FakeAuthRepository();
      await openSessions(tester, repo);
      expect(byId('session_list'), findsOneWidget);
      expect(find.text('Sesi ini'), findsOneWidget);
      expect(
        byId('session_revoke_button'),
        findsOneWidget,
        reason: 'hanya sesi lain yang bisa dicabut',
      );
    });

    testWidgets('mencabut sesi lain lalu daftar dimuat ulang', (tester) async {
      final repo = FakeAuthRepository();
      await openSessions(tester, repo);
      await tapId(tester, 'session_revoke_button');
      expect(repo.calls, contains('revoke:s-other'));
      expect(byId('session_revoke_button'), findsNothing);
      expect(find.text('Sesi ini'), findsOneWidget);
    });

    testWidgets('hanya satu sesi: keadaan kosong untuk sesi lain', (
      tester,
    ) async {
      final repo = FakeAuthRepository()
        ..sessions = [sessionItem('s-current', current: true)];
      await openSessions(tester, repo);
      expect(find.text('Tidak ada sesi lain.'), findsOneWidget);
    });

    testWidgets('galat memuat sesi tampil di auth_error_text', (tester) async {
      final repo = FakeAuthRepository()
        ..sessionsError = apiError(
          500,
          'INTERNAL',
          'Terjadi kesalahan. Coba lagi.',
        );
      await openSessions(tester, repo);
      expect(errorText(tester), 'Terjadi kesalahan. Coba lagi.');
    });
  });
}
