import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Aliran status online (true = ada jaringan apa pun). Dipisah agar mudah diganti di tes.
final onlineStreamProvider = Provider<Stream<bool>>(
  (_) => Connectivity().onConnectivityChanged.map(
    (r) => r.any((e) => e != ConnectivityResult.none),
  ),
);

final onlineProvider = StreamProvider<bool>(
  (ref) => ref.watch(onlineStreamProvider),
);
