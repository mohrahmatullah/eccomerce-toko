import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../../core/network/connectivity.dart';
import '../../../../core/theme/app_tokens.dart';
import '../../../../core/widgets/ddk_layout.dart';
import '../../../../core/widgets/ddk_logo.dart';

/// Label peran di samping nama aplikasi pada kerangka bermerek.
const authRoleLabel = 'Penjual';

/// Kerangka layar sebelum masuk: merek, judul, kartu form. Dapat digulir saat keyboard tampil
/// dan konten dibatasi lebar 640 (skill flutter-build-responsive-layout).
class AuthShell extends StatelessWidget {
  const AuthShell({
    super.key,
    required this.title,
    required this.body,
    this.subtitle,
    this.step,
    this.footer = const [],
  });

  final String title;
  final String? subtitle;
  final List<Widget> body;

  /// Contoh `(1, 2)` menampilkan "Langkah 1 dari 2".
  final (int, int)? step;

  /// Tautan sekunder di bawah kartu.
  final List<Widget> footer;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, c) => SingleChildScrollView(
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 24),
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: c.maxHeight - 40),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const _Brand(),
                  const SizedBox(height: 28),
                  if (step != null) ...[
                    AuthStepBadge(step!.$1, step!.$2),
                    const SizedBox(height: 10),
                  ],
                  Semantics(
                    header: true,
                    child: Text(
                      title,
                      style: text.headlineMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                        letterSpacing: -0.3,
                      ),
                    ),
                  ),
                  if (subtitle != null) ...[
                    const SizedBox(height: 6),
                    Text(
                      subtitle!,
                      style: text.bodyMedium?.copyWith(
                        color: AppTokens.mutedForeground,
                      ),
                    ),
                  ],
                  const SizedBox(height: 20),
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(20),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: body,
                      ),
                    ),
                  ),
                  if (footer.isNotEmpty) ...[
                    const SizedBox(height: 8),
                    ...footer,
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Brand extends StatelessWidget {
  const _Brand();

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Semantics(
      identifier: 'auth_brand',
      container: true,
      label: 'DariDanKe $authRoleLabel',
      child: ExcludeSemantics(
        child: Row(
          children: [
            const DdkLogoMark(size: 36),
            const SizedBox(width: 10),
            Flexible(
              child: Text.rich(
                TextSpan(
                  children: [
                    TextSpan(
                      text: 'DariDanKe ',
                      style: text.titleMedium?.copyWith(
                        fontWeight: FontWeight.w800,
                        color: AppTokens.primary,
                      ),
                    ),
                    TextSpan(
                      text: authRoleLabel,
                      style: text.titleMedium?.copyWith(
                        fontWeight: FontWeight.w500,
                        color: AppTokens.mutedForeground,
                      ),
                    ),
                  ],
                ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Kerangka layar di dalam aplikasi (Toko, onboarding, form produk): judul dan satu kartu.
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
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const SizedBox(height: 16),
              Semantics(
                header: true,
                child: Text(
                  title,
                  style: text.headlineSmall?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
              if (subtitle != null) ...[
                const SizedBox(height: 6),
                Text(
                  subtitle!,
                  style: text.bodyMedium?.copyWith(
                    color: AppTokens.mutedForeground,
                  ),
                ),
              ],
              const SizedBox(height: 16),
              Card(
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

/// Lencana "Langkah n dari m".
class AuthStepBadge extends StatelessWidget {
  const AuthStepBadge(this.current, this.total, {super.key});
  final int current;
  final int total;

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.centerLeft,
    child: DdkStatusPill(
      'Langkah $current dari $total',
      tone: DdkTone.neutral,
      showDot: false,
    ),
  );
}

/// Kolom isian berlabel. `obscure` menambah tombol lihat/sembunyikan (id `<id>_toggle`).
class AuthTextField extends StatefulWidget {
  const AuthTextField({
    super.key,
    required this.id,
    required this.label,
    required this.controller,
    this.obscure = false,
    this.keyboard,
    this.enabled = true,
    this.onChanged,
    this.helper,
    this.errorText,
    this.icon,
    this.autofillHints,
    this.textInputAction,
    this.onSubmitted,
  });

  final String id;
  final String label;
  final TextEditingController controller;
  final bool obscure;
  final TextInputType? keyboard;
  final bool enabled;
  final ValueChanged<String>? onChanged;

  /// Petunjuk tetap di bawah kolom.
  final String? helper;

  /// Galat kolom (menggantikan petunjuk); teks, bukan hanya warna.
  final String? errorText;
  final IconData? icon;
  final Iterable<String>? autofillHints;
  final TextInputAction? textInputAction;
  final ValueChanged<String>? onSubmitted;

  @override
  State<AuthTextField> createState() => _AuthTextFieldState();
}

class _AuthTextFieldState extends State<AuthTextField> {
  late bool _hidden = widget.obscure;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Semantics(
        identifier: widget.id,
        child: TextField(
          controller: widget.controller,
          obscureText: _hidden,
          keyboardType: widget.keyboard,
          enabled: widget.enabled,
          onChanged: widget.onChanged,
          autofillHints: widget.autofillHints,
          textInputAction: widget.textInputAction,
          onSubmitted: widget.onSubmitted,
          decoration: InputDecoration(
            labelText: widget.label,
            helperText: widget.helper,
            helperMaxLines: 2,
            errorText: widget.errorText,
            errorMaxLines: 2,
            prefixIcon: widget.icon == null ? null : Icon(widget.icon),
            suffixIcon: widget.obscure
                ? Semantics(
                    identifier: '${widget.id}_toggle',
                    child: IconButton(
                      tooltip: _hidden
                          ? 'Tampilkan password'
                          : 'Sembunyikan password',
                      icon: Icon(
                        _hidden
                            ? Icons.visibility_outlined
                            : Icons.visibility_off_outlined,
                      ),
                      onPressed: () => setState(() => _hidden = !_hidden),
                    ),
                  )
                : null,
          ),
        ),
      ),
    );
  }
}

/// Kolom kode OTP 6 digit: angka saja, huruf besar berjarak.
class AuthOtpField extends StatelessWidget {
  const AuthOtpField({
    super.key,
    required this.id,
    required this.controller,
    this.label = 'Kode OTP',
    this.onChanged,
  });

  final String id;
  final TextEditingController controller;
  final String label;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Semantics(
        identifier: id,
        child: TextField(
          controller: controller,
          keyboardType: TextInputType.number,
          textAlign: TextAlign.center,
          autofillHints: const [AutofillHints.oneTimeCode],
          inputFormatters: [
            FilteringTextInputFormatter.digitsOnly,
            LengthLimitingTextInputFormatter(6),
          ],
          onChanged: onChanged,
          style: Theme.of(context).textTheme.headlineSmall
              ?.copyWith(fontWeight: FontWeight.w700, letterSpacing: 8),
          decoration: InputDecoration(
            labelText: label,
            counterText: '',
            helperText: '6 digit dari WhatsApp',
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
      padding: const EdgeInsets.only(bottom: 14),
      child: Semantics(
        identifier: 'auth_error_text',
        liveRegion: true,
        container: true,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: AppTokens.dangerSoft,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Padding(
                  padding: EdgeInsets.only(top: 1),
                  child: Icon(
                    Icons.error_outline,
                    size: 20,
                    color: AppTokens.danger,
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    message!,
                    style: Theme.of(context).textTheme.bodyMedium
                        ?.copyWith(color: AppTokens.foreground),
                  ),
                ),
              ],
            ),
          ),
        ),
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
          minimumSize: const Size.fromHeight(52),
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
