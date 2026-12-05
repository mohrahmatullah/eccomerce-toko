import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../../core/network/connectivity.dart';
import '../../../../core/theme/app_tokens.dart';

/// Kerangka layar auth: gutter 16, kartu bayangan lembut tanpa garis.
class AuthScaffold extends StatelessWidget {
  const AuthScaffold({
    super.key,
    required this.title,
    required this.children,
    this.subtitle,
  });

  final String title;
  final String? subtitle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const SizedBox(height: 24),
              Text(
                title,
                style: text.headlineSmall?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
              if (subtitle != null) ...[
                const SizedBox(height: 8),
                Text(
                  subtitle!,
                  style: text.bodyMedium?.copyWith(
                    color: AppTokens.mutedForeground,
                  ),
                ),
              ],
              const SizedBox(height: 24),
              Card(
                elevation: 2,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: children,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class AuthTextField extends StatelessWidget {
  const AuthTextField({
    super.key,
    required this.id,
    required this.label,
    required this.controller,
    this.obscure = false,
    this.keyboard,
    this.enabled = true,
    this.onChanged,
  });

  final String id;
  final String label;
  final TextEditingController controller;
  final bool obscure;
  final TextInputType? keyboard;
  final bool enabled;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Semantics(
        identifier: id,
        child: TextField(
          controller: controller,
          obscureText: obscure,
          keyboardType: keyboard,
          enabled: enabled,
          onChanged: onChanged,
          decoration: InputDecoration(
            labelText: label,
            border: OutlineInputBorder(borderRadius: BorderRadius.circular(12)),
          ),
        ),
      ),
    );
  }
}

/// Galat dari server, ditampilkan apa adanya (kode stabil di balik pesan id-ID).
class AuthErrorText extends StatelessWidget {
  const AuthErrorText(this.message, {super.key});
  final String? message;

  @override
  Widget build(BuildContext context) {
    if (message == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Semantics(
        identifier: 'auth_error_text',
        liveRegion: true,
        child: Text(message!, style: const TextStyle(color: AppTokens.danger)),
      ),
    );
  }
}

/// Satu aksi utama per layar: oranye (`accent`).
class AuthPrimaryButton extends ConsumerWidget {
  const AuthPrimaryButton({
    super.key,
    required this.id,
    required this.label,
    required this.onPressed,
    this.loading = false,
  });

  final String id;
  final String label;
  final VoidCallback? onPressed;
  final bool loading;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Semantics(
      identifier: id,
      child: FilledButton(
        onPressed: loading || isOffline(ref) ? null : onPressed,
        style: FilledButton.styleFrom(
          backgroundColor: AppTokens.accent,
          foregroundColor: AppTokens.onAccent,
          minimumSize: const Size.fromHeight(AppTokens.touchMin),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(12),
          ),
        ),
        child: loading
            ? const SizedBox(
                width: 20,
                height: 20,
                child: CircularProgressIndicator(strokeWidth: 2),
              )
            : Text(label),
      ),
    );
  }
}

class AuthLinkButton extends StatelessWidget {
  const AuthLinkButton({
    super.key,
    required this.id,
    required this.label,
    required this.onPressed,
  });

  final String id;
  final String label;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      identifier: id,
      child: TextButton(
        onPressed: onPressed,
        style: TextButton.styleFrom(
          minimumSize: const Size.fromHeight(AppTokens.touchMin),
          foregroundColor: AppTokens.primary,
        ),
        child: Text(label),
      ),
    );
  }
}
