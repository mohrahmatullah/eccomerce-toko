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

  String? get _nameHint {
    final n = _name.text.trim();
    if (n.isEmpty) return null;
    return n.length < 2 || n.length > 60 ? 'Nama 2-60 karakter.' : null;
  }

  String? get _phoneHint {
    final p = _phone.text.trim();
    if (p.isEmpty) return null;
    return _phonePattern.hasMatch(p)
        ? null
        : 'Gunakan nomor WhatsApp, contoh 081234567890.';
  }

  String? get _passwordHint {
    final p = _password.text;
    if (p.isEmpty) return null;
    return p.length < 8 || p.length > 128 ? 'Password 8-128 karakter.' : null;
  }

  @override
  Widget build(BuildContext context) {
    return AuthShell(
      title: 'Daftar',
      subtitle: 'Kode verifikasi akan dikirim ke WhatsApp Anda.',
      step: (1, 2),
      body: [
        AuthTextField(
          id: 'auth_name_input',
          label: 'Nama lengkap',
          controller: _name,
          icon: Icons.person_outline,
          errorText: _nameHint,
          autofillHints: const [AutofillHints.name],
          textInputAction: TextInputAction.next,
          onChanged: (_) => setState(() {}),
        ),
        AuthTextField(
          id: 'auth_phone_input',
          label: 'Nomor WhatsApp',
          controller: _phone,
          keyboard: TextInputType.phone,
          icon: Icons.phone_outlined,
          errorText: _phoneHint,
          autofillHints: const [AutofillHints.telephoneNumber],
          textInputAction: TextInputAction.next,
          onChanged: (_) => setState(() {}),
        ),
        AuthTextField(
          id: 'auth_password_input',
          label: 'Password',
          controller: _password,
          obscure: true,
          icon: Icons.lock_outline,
          helper: 'Minimal 8 karakter.',
          errorText: _passwordHint,
          autofillHints: const [AutofillHints.newPassword],
          textInputAction: TextInputAction.done,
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
        const SizedBox(height: 8),
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'auth_request_otp_button',
          label: 'Kirim kode OTP',
          onPressed: _valid ? _requestOtp : null,
          loading: _loading,
        ),
      ],
      footer: [
        AuthLinkButton(
          id: 'auth_go_login_button',
          label: 'Sudah punya akun? Masuk',
          onPressed: () => context.go('/login'),
        ),
      ],
    );
  }
}
