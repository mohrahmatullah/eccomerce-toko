import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../network/connectivity.dart';
import '../theme/app_tokens.dart';

const _message = 'Anda sedang offline. Periksa koneksi internet.';

/// Banner offline di atas seluruh layar; aksi yang butuh server dinonaktifkan oleh widgetnya sendiri.
class OfflineBanner extends ConsumerWidget {
  const OfflineBanner({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final offline = isOffline(ref);
    // `verticalDirection: up` dengan banner di urutan terakhir: tampil di atas, tetapi Navigator
    // tetap anak pertama (state dan isian form tidak dibangun ulang saat status berubah), dan
    // simpul semantik banner muncul di pohon (banner yang mendahului Navigator tidak muncul).
    return Column(
      verticalDirection: VerticalDirection.up,
      children: [
        Expanded(
          child: MediaQuery.removePadding(
            context: context,
            removeTop: offline,
            child: child,
          ),
        ),
        if (offline)
          Semantics(
            identifier: 'offline_banner',
            container: true,
            liveRegion: true,
            label: _message,
            child: ExcludeSemantics(
              child: Material(
                color: AppTokens.warningSoft,
                child: SafeArea(
                  bottom: false,
                  child: const Padding(
                    padding: EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                    child: Row(
                      children: [
                        Icon(
                          Icons.cloud_off,
                          size: 18,
                          color: AppTokens.warning,
                        ),
                        SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            _message,
                            style: TextStyle(color: AppTokens.warning),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
