import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../features/home/presentation/shell_page.dart';

/// Rute awal. Guard auth (GPS gate + auth) ditambahkan oleh change auth-rbac-isolation (8m).
final appRouterProvider = Provider<GoRouter>((_) {
  return GoRouter(
    routes: [GoRoute(path: '/', builder: (_, _) => const ShellPage())],
  );
});
