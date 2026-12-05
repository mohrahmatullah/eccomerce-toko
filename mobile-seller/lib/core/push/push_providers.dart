import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../features/auth/presentation/auth_providers.dart';
import '../network/connectivity.dart';
import '../providers.dart';
import 'fcm_service.dart';

final pushGatewayProvider = Provider<PushGateway>((_) => FirebasePushGateway());

final fcmServiceProvider = Provider<FcmService>(
  (ref) => FcmService(
    gateway: ref.watch(pushGatewayProvider),
    dio: ref.watch(dioProvider),
    registerPath: '/seller/devices/fcm',
    channels: const [newOrderAlarmChannel],
    online: ref.watch(onlineStreamProvider),
  ),
);

/// Jalankan push selama status signedIn; hentikan saat signedOut. Ditonton sekali di `App`.
final pushLifecycleProvider = Provider<void>((ref) {
  final svc = ref.watch(fcmServiceProvider);
  ref.listen(authControllerProvider.select((s) => s.status), (_, s) {
    s == AuthStatus.signedIn ? svc.start() : svc.stop();
  }, fireImmediately: true);
  ref.onDispose(svc.stop);
});
