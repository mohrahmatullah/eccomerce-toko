import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../onboarding/data/store_api.dart';

/// Mengirim heartbeat tiap 60 detik selama aplikasi terbuka agar toko tidak dianggap offline.
/// Galat (offline, belum punya toko) diabaikan; server membatasi tulis DB 5 menit sekali.
class HeartbeatHost extends ConsumerStatefulWidget {
  const HeartbeatHost({
    super.key,
    required this.child,
    this.interval = const Duration(seconds: 60),
  });

  final Widget child;
  final Duration interval;

  @override
  ConsumerState<HeartbeatHost> createState() => _HeartbeatHostState();
}

class _HeartbeatHostState extends ConsumerState<HeartbeatHost> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(widget.interval, (_) => _beat());
  }

  Future<void> _beat() async {
    try {
      await ref.read(storeApiProvider).heartbeat();
    } catch (_) {
      // sengaja diam: heartbeat bukan aksi pengguna
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
