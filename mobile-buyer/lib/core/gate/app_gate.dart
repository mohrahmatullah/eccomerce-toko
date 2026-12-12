import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../features/auth/presentation/auth_providers.dart';
import '../config/env.dart';
import '../network/error_mapper.dart';
import 'gate_providers.dart';
import 'version.dart';

const playStoreUrl =
    'https://play.google.com/store/apps/details?id=com.daridanke.buyer';

/// Gerbang tingkat aplikasi: force-update (BUY-PRF) dan persetujuan berversi (PRV-01). Layar pemblokir
/// tidak dapat ditutup; selama tampil tidak ada fitur yang dapat diakses.
class AppGate extends ConsumerStatefulWidget {
  const AppGate({super.key, required this.child});
  final Widget child;

  @override
  ConsumerState<AppGate> createState() => _AppGateState();
}

class _AppGateState extends ConsumerState<AppGate> {
  @override
  void initState() {
    super.initState();
    Future.microtask(_checkVersion);
  }

  Future<void> _checkVersion() async {
    try {
      final min = await ref.read(gateApiProvider).minVersion();
      if (min != null && isOlderVersion(Env.appVersion, min)) {
        ref.read(gateProvider.notifier).requireUpdate();
      }
    } on ApiException {
      // Offline atau server tidak terjangkau: pemeriksaan diulang oleh respons 426 berikutnya.
    }
  }

  Future<void> _checkConsent() async {
    try {
      final c = await ref.read(gateApiProvider).consents();
      ref.read(gateProvider.notifier).setConsentRequired(c.required);
    } on ApiException {
      // Gagal baca: server tetap menolak dengan 403 CONSENT_REQUIRED bila memang kedaluwarsa.
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(authControllerProvider, (prev, next) {
      if (next.status == AuthStatus.signedIn &&
          prev?.status != AuthStatus.signedIn) {
        _checkConsent();
      }
      if (next.status == AuthStatus.signedOut) {
        ref.read(gateProvider.notifier).setConsentRequired(false);
      }
    });
    final gate = ref.watch(gateProvider);
    final signedIn =
        ref.watch(authControllerProvider).status == AuthStatus.signedIn;
    if (gate.forceUpdate) return const ForceUpdateScreen();
    if (gate.consentRequired && signedIn) return const ConsentScreen();
    return widget.child;
  }
}

class ForceUpdateScreen extends StatelessWidget {
  const ForceUpdateScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      child: Scaffold(
        body: SafeArea(
          child: Semantics(
            identifier: 'force_update_screen',
            container: true,
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'Perbarui aplikasi',
                    style: Theme.of(context).textTheme.headlineSmall,
                  ),
                  const SizedBox(height: 8),
                  const Text('Perbarui aplikasi untuk melanjutkan.'),
                  const SizedBox(height: 24),
                  Semantics(
                    identifier: 'force_update_cta',
                    child: FilledButton(
                      onPressed: () => launchUrl(
                        Uri.parse(playStoreUrl),
                        mode: LaunchMode.externalApplication,
                      ),
                      child: const Text('Perbarui sekarang'),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class ConsentScreen extends ConsumerStatefulWidget {
  const ConsentScreen({super.key});

  @override
  ConsumerState<ConsentScreen> createState() => _ConsentScreenState();
}

class _ConsentScreenState extends ConsumerState<ConsentScreen> {
  var _busy = false;
  String? _error;

  Future<void> _accept() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final api = ref.read(gateApiProvider);
      final c = await api.consents();
      if (c.tosAccepted != c.tosVersion) {
        await api.accept('TOS', c.tosVersion);
      }
      if (c.privacyAccepted != c.privacyVersion) {
        await api.accept('PRIVACY', c.privacyVersion);
      }
      ref.read(gateProvider.notifier).setConsentRequired(false);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      child: Scaffold(
        body: SafeArea(
          child: Semantics(
            identifier: 'consent_screen',
            container: true,
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'Syarat dan Kebijakan Privasi diperbarui',
                    style: Theme.of(context).textTheme.headlineSmall,
                  ),
                  const SizedBox(height: 8),
                  const Text(
                    'Setujui syarat dan kebijakan privasi terbaru untuk melanjutkan.',
                  ),
                  if (_error != null) ...[
                    const SizedBox(height: 12),
                    Text(
                      _error!,
                      style: TextStyle(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    ),
                  ],
                  const SizedBox(height: 24),
                  Semantics(
                    identifier: 'consent_accept',
                    child: FilledButton(
                      onPressed: _busy ? null : _accept,
                      child: const Text('Setuju dan lanjutkan'),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
