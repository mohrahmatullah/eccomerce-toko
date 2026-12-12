import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../network/insecure_connection.dart';
import '../theme/app_tokens.dart';

const insecureConnectionMessage = 'Koneksi tidak aman.';

/// Bila pinning gagal, seluruh layar diganti pemberitahuan ini: tidak ada data dimuat atau dikirim.
class InsecureConnectionGuard extends ConsumerWidget {
  const InsecureConnectionGuard({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!ref.watch(insecureConnectionProvider)) return child;
    return Material(
      color: AppTokens.surface,
      child: SafeArea(
        child: Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Semantics(
              identifier: 'insecure_connection_notice',
              container: true,
              liveRegion: true,
              label:
                  '$insecureConnectionMessage Sambungan ke server tidak dapat dipercaya.',
              child: ExcludeSemantics(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(
                      Icons.gpp_bad_outlined,
                      size: 48,
                      color: AppTokens.danger,
                    ),
                    const SizedBox(height: 16),
                    Text(
                      insecureConnectionMessage,
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                    const SizedBox(height: 8),
                    const Text(
                      'Sambungan ke server tidak dapat dipercaya. Pindah ke jaringan lain lalu buka ulang aplikasi.',
                      textAlign: TextAlign.center,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
