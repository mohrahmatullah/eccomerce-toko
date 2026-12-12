import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../config/env.dart';
import '../network/error_mapper.dart';
import 'back_blocker.dart';
import 'gate_providers.dart';
import 'version.dart';

const playStoreUrl =
    'https://play.google.com/store/apps/details?id=com.daridanke.seller';

/// Force-update (BUY-PRF, FRD §4.0 `min_app_version.seller`): layar non-dismissible, tanpa akses fitur.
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
    Future.microtask(_check);
  }

  Future<void> _check() async {
    try {
      final min = await ref.read(gateApiProvider).minVersion();
      if (min != null && isOlderVersion(Env.appVersion, min)) {
        ref.read(forceUpdateProvider.notifier).require();
      }
    } on ApiException {
      // Offline atau server tidak terjangkau: respons 426 berikutnya tetap menyalakan layar ini.
    }
  }

  @override
  Widget build(BuildContext context) {
    if (ref.watch(forceUpdateProvider)) return const ForceUpdateScreen();
    return widget.child;
  }
}

class ForceUpdateScreen extends StatelessWidget {
  const ForceUpdateScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return BackBlocker(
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
