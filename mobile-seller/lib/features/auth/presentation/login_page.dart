import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/auth_models.dart';
import 'auth_providers.dart';
import 'widgets/auth_widgets.dart';

class LoginPage extends ConsumerStatefulWidget {
  const LoginPage({super.key});

  @override
  ConsumerState<LoginPage> createState() => _LoginPageState();
}

class _LoginPageState extends ConsumerState<LoginPage> {
  final _phone = TextEditingController();
  final _password = TextEditingController();
  final _otp = TextEditingController();
  bool _otpRequired = false;
  bool _loading = false;
  String? _error;

  @override
  void dispose() {
    _phone.dispose();
    _password.dispose();
    _otp.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final r = await ref
          .read(authRepositoryProvider)
          .login(
            phone: _phone.text.trim(),
            password: _password.text,
            otpCode: _otpRequired ? _otp.text.trim() : null,
          );
      switch (r) {
        case LoginSignedIn(:final session):
          ref.read(authControllerProvider.notifier).signedIn(session);
        case LoginOtpRequired():
          if (mounted) setState(() => _otpRequired = true);
      }
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AuthShell(
      title: 'Masuk penjual',
      subtitle: 'Kelola toko dan pesanan Anda.',
      body: [
        AuthTextField(
          id: 'auth_phone_input',
          label: 'Nomor WhatsApp',
          controller: _phone,
          keyboard: TextInputType.phone,
          icon: Icons.phone_outlined,
          autofillHints: const [AutofillHints.telephoneNumber],
          textInputAction: TextInputAction.next,
        ),
        AuthTextField(
          id: 'auth_password_input',
          label: 'Password',
          controller: _password,
          obscure: true,
          icon: Icons.lock_outline,
          autofillHints: const [AutofillHints.password],
          textInputAction: TextInputAction.done,
        ),
        if (_otpRequired) ...[
          const Padding(
            padding: EdgeInsets.only(bottom: 14),
            child: Text(
              'Perangkat baru. Masukkan kode yang dikirim ke WhatsApp Anda.',
            ),
          ),
          AuthOtpField(id: 'auth_otp_input', controller: _otp),
        ],
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'auth_submit_button',
          label: 'Masuk',
          onPressed: _submit,
          loading: _loading,
        ),
      ],
      footer: [
        AuthLinkButton(
          id: 'auth_go_forgot_button',
          label: 'Lupa password?',
          onPressed: () => context.go('/forgot'),
        ),
        AuthLinkButton(
          id: 'auth_go_register_button',
          label: 'Daftar akun baru',
          onPressed: () => context.go('/register'),
        ),
      ],
    );
  }
}
