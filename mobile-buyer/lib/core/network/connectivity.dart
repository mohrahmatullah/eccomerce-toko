import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// `true` bila ada antarmuka jaringan; `false` saat offline (hanya `none`).
/// Mengukur ketersediaan jaringan, bukan keterjangkauan server (galat jaringan ditangani `error_mapper`).
final onlineProvider = StreamProvider<bool>((ref) async* {
  final c = Connectivity();
  bool online(List<ConnectivityResult> r) =>
      r.any((x) => x != ConnectivityResult.none);
  yield online(await c.checkConnectivity());
  yield* c.onConnectivityChanged.map(online);
});

/// Offline hanya bila sudah pasti; sebelum ada nilai dianggap online (tidak mengunci UI).
bool isOffline(WidgetRef ref) => ref.watch(onlineProvider).value == false;

/// Aliran status online untuk layanan push (daftar ulang token saat jaringan kembali).
/// Diturunkan dari [onlineProvider] sehingga tes cukup meng-override satu provider.
final onlineStreamProvider = Provider<Stream<bool>>((ref) {
  final c = StreamController<bool>.broadcast();
  ref.listen(onlineProvider, (_, v) {
    final x = v.value;
    if (x != null) c.add(x);
  }, fireImmediately: true);
  ref.onDispose(c.close);
  return c.stream;
});
