import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/auth_repository.dart';
import '../../../core/network/connectivity.dart';
import 'auth_providers.dart';
import 'widgets/auth_widgets.dart';

class RegisterOtpPage extends ConsumerStatefulWidget {
  const RegisterOtpPage({super.key});

  @override
  ConsumerState<RegisterOtpPage> createState() => _RegisterOtpPageState();
}

class _RegisterOtpPageState extends ConsumerState<RegisterOtpPage> {
  final _otp = TextEditingController();
  Timer? _timer;
  int _cooldown = 0;
  bool _loading = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _startCooldown(ref.read(registerDraftProvider)?.resendAfterSec ?? 60);
  }

  @override
  void dispose() {
    _timer?.cancel();
    _otp.dispose();
    super.dispose();
  }

  void _startCooldown(int seconds) {
    _timer?.cancel();
    setState(() => _cooldown = seconds);
    _timer = Timer.periodic(const Duration(seconds: 1), (t) {
      if (_cooldown <= 1) {
        t.cancel();
      }
      if (mounted) {
        setState(() => _cooldown = _cooldown > 0 ? _cooldown - 1 : 0);
      }
    });
  }

  Future<void> _submit() async {
    final draft = ref.read(registerDraftProvider);
    if (draft == null) return;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final session = await ref
          .read(authRepositoryProvider)
          .register(
            phone: draft.phone,
            otpCode: _otp.text.trim(),
            fullName: draft.fullName,
            password: draft.password,
            acceptTos: true,
          );
      ref.read(registerDraftProvider.notifier).set(null);
      ref.read(authControllerProvider.notifier).signedIn(session);
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _resend() async {
    final draft = ref.read(registerDraftProvider);
    if (draft == null) return;
    setState(() => _error = null);
    try {
      final resend = await ref
          .read(authRepositoryProvider)
          .requestOtp(draft.phone, OtpPurpose.register);
      _startCooldown(resend);
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final phone = ref.watch(registerDraftProvider)?.phone ?? '';
    return AuthScaffold(
      title: 'Verifikasi nomor',
      subtitle: 'Masukkan 6 digit kode yang dikirim ke $phone.',
      children: [
        AuthTextField(
          id: 'auth_otp_input',
          label: 'Kode OTP',
          controller: _otp,
          keyboard: TextInputType.number,
        ),
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'auth_submit_button',
          label: 'Verifikasi dan daftar',
          onPressed: _submit,
          loading: _loading,
        ),
        Semantics(
          identifier: 'auth_resend_button',
          child: TextButton(
            onPressed: _cooldown > 0 || isOffline(ref) ? null : _resend,
            child: Text(
              _cooldown > 0
                  ? 'Kirim ulang kode ($_cooldown dtk)'
                  : 'Kirim ulang kode',
            ),
          ),
        ),
        AuthLinkButton(
          id: 'auth_back_button',
          label: 'Ubah data pendaftaran',
          onPressed: () => context.go('/register'),
        ),
      ],
    );
  }
}
