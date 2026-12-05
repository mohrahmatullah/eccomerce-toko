import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/auth_repository.dart';
import 'auth_providers.dart';
import 'widgets/auth_widgets.dart';

final _phonePattern = RegExp(r'^(\+62|62|0)8[0-9]{8,12}$');

class RegisterPage extends ConsumerStatefulWidget {
  const RegisterPage({super.key});

  @override
  ConsumerState<RegisterPage> createState() => _RegisterPageState();
}

class _RegisterPageState extends ConsumerState<RegisterPage> {
  final _name = TextEditingController();
  final _phone = TextEditingController();
  final _password = TextEditingController();
  bool _tos = false;
  bool _loading = false;
  String? _error;

  @override
  void dispose() {
    _name.dispose();
    _phone.dispose();
    _password.dispose();
    super.dispose();
  }

  // Cermin aturan server (FRD BUY-AUTH-01); server tetap menjadi penentu akhir.
  bool get _valid {
    final name = _name.text.trim();
    return name.length >= 2 &&
        name.length <= 60 &&
        _phonePattern.hasMatch(_phone.text.trim()) &&
        _password.text.length >= 8 &&
        _password.text.length <= 128 &&
        _tos;
  }

  Future<void> _requestOtp() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final phone = _phone.text.trim();
      final resend = await ref
          .read(authRepositoryProvider)
          .requestOtp(phone, OtpPurpose.register);
      ref
          .read(registerDraftProvider.notifier)
          .set(
            RegisterDraft(
              fullName: _name.text.trim(),
              phone: phone,
              password: _password.text,
              resendAfterSec: resend,
            ),
          );
      if (mounted) context.go('/register/otp');
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AuthScaffold(
      title: 'Daftar',
      subtitle: 'Kode verifikasi akan dikirim ke WhatsApp Anda.',
      children: [
        AuthTextField(
          id: 'auth_name_input',
          label: 'Nama lengkap',
          controller: _name,
          onChanged: (_) => setState(() {}),
        ),
        AuthTextField(
          id: 'auth_phone_input',
          label: 'Nomor WhatsApp',
          controller: _phone,
          keyboard: TextInputType.phone,
          onChanged: (_) => setState(() {}),
        ),
        AuthTextField(
          id: 'auth_password_input',
          label: 'Password (minimal 8 karakter)',
          controller: _password,
          obscure: true,
          onChanged: (_) => setState(() {}),
        ),
        Semantics(
          identifier: 'auth_tos_checkbox',
          child: CheckboxListTile(
            value: _tos,
            onChanged: (v) => setState(() => _tos = v ?? false),
            controlAffinity: ListTileControlAffinity.leading,
            contentPadding: EdgeInsets.zero,
            title: const Text(
              'Saya menyetujui Ketentuan Layanan dan Kebijakan Privasi',
            ),
          ),
        ),
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'auth_request_otp_button',
          label: 'Kirim kode OTP',
          onPressed: _valid ? _requestOtp : null,
          loading: _loading,
        ),
        AuthLinkButton(
          id: 'auth_go_login_button',
          label: 'Sudah punya akun? Masuk',
          onPressed: () => context.go('/login'),
        ),
      ],
    );
  }
}
