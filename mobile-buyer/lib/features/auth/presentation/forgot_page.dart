import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/auth_repository.dart';
import 'auth_providers.dart';
import 'widgets/auth_widgets.dart';

class ForgotPage extends ConsumerStatefulWidget {
  const ForgotPage({super.key});

  @override
  ConsumerState<ForgotPage> createState() => _ForgotPageState();
}

class _ForgotPageState extends ConsumerState<ForgotPage> {
  final _phone = TextEditingController();
  final _otp = TextEditingController();
  final _newPassword = TextEditingController();
  bool _sent = false;
  bool _loading = false;
  String? _error;

  @override
  void dispose() {
    _phone.dispose();
    _otp.dispose();
    _newPassword.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final repo = ref.read(authRepositoryProvider);
      final phone = _phone.text.trim();
      if (!_sent) {
        await repo.requestOtp(phone, OtpPurpose.resetPassword);
        if (mounted) setState(() => _sent = true);
      } else {
        await repo.resetPassword(
          phone: phone,
          otpCode: _otp.text.trim(),
          newPassword: _newPassword.text,
        );
        if (mounted) context.go('/login');
      }
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AuthScaffold(
      title: 'Lupa password',
      subtitle: _sent
          ? 'Jika nomor terdaftar, kode dikirim ke WhatsApp.'
          : 'Kami kirim kode verifikasi ke WhatsApp Anda.',
      children: [
        AuthTextField(
          id: 'auth_phone_input',
          label: 'Nomor WhatsApp',
          controller: _phone,
          keyboard: TextInputType.phone,
          enabled: !_sent,
        ),
        if (_sent) ...[
          AuthTextField(
            id: 'auth_otp_input',
            label: 'Kode OTP',
            controller: _otp,
            keyboard: TextInputType.number,
          ),
          AuthTextField(
            id: 'auth_new_password_input',
            label: 'Password baru',
            controller: _newPassword,
            obscure: true,
          ),
        ],
        AuthErrorText(_error),
        AuthPrimaryButton(
          id: 'auth_submit_button',
          label: _sent ? 'Ganti password' : 'Kirim kode',
          onPressed: _submit,
          loading: _loading,
        ),
        AuthLinkButton(
          id: 'auth_back_button',
          label: 'Kembali ke login',
          onPressed: () => context.go('/login'),
        ),
      ],
    );
  }
}
