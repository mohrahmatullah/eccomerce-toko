import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'core/gate/app_gate.dart';
import 'core/push/push_providers.dart';
import 'core/router/app_router.dart';
import 'core/theme/app_theme.dart';
import 'core/theme/theme_controller.dart';
import 'core/widgets/insecure_connection_notice.dart';
import 'core/widgets/ddk_layout.dart';
import 'core/widgets/offline_banner.dart';

class App extends ConsumerWidget {
  const App({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(pushLifecycleProvider);
    return MaterialApp.router(
      title: 'DariDanKe Pembeli',
      theme: buildAppTheme(),
      darkTheme: buildAppTheme(brightness: Brightness.dark),
      themeMode: ref.watch(themeModeProvider),
      routerConfig: ref.watch(appRouterProvider),
      builder: (context, child) => InsecureConnectionGuard(
        child: AppGate(
          child: OfflineBanner(child: DdkViewport(child: child!)),
        ),
      ),
    );
  }
}
