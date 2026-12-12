import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../data/auth_repository_impl.dart';
import '../domain/auth_models.dart';
import '../domain/auth_repository.dart';

final authRepositoryProvider = Provider<AuthRepository>(
  (ref) => AuthRepositoryImpl(
    ref.watch(dioProvider),
    ref.watch(secureStoreProvider),
  ),
);

enum AuthStatus { unknown, signedOut, signedIn }

class AuthState {
  const AuthState(this.status, [this.user]);
  final AuthStatus status;
  final AuthUser? user;
}

class AuthController extends Notifier<AuthState> {
  @override
  AuthState build() {
    ref.listen(
      sessionExpiredProvider,
      (_, _) => state = const AuthState(AuthStatus.signedOut),
    );
    Future.microtask(restore);
    return const AuthState(AuthStatus.unknown);
  }

  Future<void> restore() async {
    final s = await ref.read(authRepositoryProvider).restore();
    state = s == null
        ? const AuthState(AuthStatus.signedOut)
        : AuthState(AuthStatus.signedIn, s.user);
  }

  void signedIn(AuthSession s) =>
      state = AuthState(AuthStatus.signedIn, s.user);

  Future<void> signOut() async {
    await ref.read(authRepositoryProvider).logout();
    state = const AuthState(AuthStatus.signedOut);
  }
}

final authControllerProvider = NotifierProvider<AuthController, AuthState>(
  AuthController.new,
);

/// Data pendaftaran yang menunggu OTP (tidak disimpan ke disk).
class RegisterDraft {
  const RegisterDraft({
    required this.fullName,
    required this.phone,
    required this.password,
    required this.resendAfterSec,
  });
  final String fullName;
  final String phone;
  final String password;
  final int resendAfterSec;
}

class RegisterDraftNotifier extends Notifier<RegisterDraft?> {
  @override
  RegisterDraft? build() => null;
  void set(RegisterDraft? d) => state = d;
}

final registerDraftProvider =
    NotifierProvider<RegisterDraftNotifier, RegisterDraft?>(
      RegisterDraftNotifier.new,
    );

/// Pesan untuk pengguna: pesan id-ID dari server, atau pesan umum bila bukan galat API.
String errorMessage(Object e) =>
    e is ApiException ? e.message : unknownErrorMessage;
