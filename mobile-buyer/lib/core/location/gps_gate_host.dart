import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';
import 'gps_gate.dart';
import 'location_service.dart';

final locationServiceProvider = Provider<LocationService>(
  (_) => GeolocatorLocationService(),
);

/// Membungkus seluruh aplikasi: memeriksa lokasi saat dibuka, pada setiap `resume`, dan saat layanan
/// lokasi berubah. Selama belum lolos, layar penuh non-dismissible menutup semua fitur (BUY-GPS-01).
class GpsGateHost extends ConsumerStatefulWidget {
  const GpsGateHost({super.key, required this.child});
  final Widget child;

  @override
  ConsumerState<GpsGateHost> createState() => _GpsGateHostState();
}

class _GpsGateHostState extends ConsumerState<GpsGateHost>
    with WidgetsBindingObserver {
  GpsGateState? _state;
  StreamSubscription<void>? _sub;
  Timer? _poll;
  bool _busy = false;

  LocationService get _service => ref.read(locationServiceProvider);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _refresh();
    _sub = _service.changes.listen((_) => _refresh(), onError: (_) {});
    // Jaring pengaman: sebagian perangkat tidak mengirim event saat layanan lokasi dimatikan.
    _poll = Timer.periodic(const Duration(seconds: 5), (_) => _refresh());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _sub?.cancel();
    _poll?.cancel();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) _refresh();
  }

  Future<void> _refresh() async {
    if (_busy) return;
    _busy = true;
    try {
      final s = evaluateGate(await _service.snapshot());
      if (mounted) setState(() => _state = s);
    } catch (_) {
      // Gagal membaca status: tetap terkunci sampai bisa diperiksa (fail closed).
      if (mounted) setState(() => _state = GpsGateState.serviceOff);
    } finally {
      _busy = false;
    }
  }

  Future<void> _act(Future<void> Function() action) async {
    await action();
    await _refresh();
  }

  @override
  Widget build(BuildContext context) {
    final s = _state;
    final blocked = s != GpsGateState.open;
    final stack = Stack(
      children: [
        Offstage(offstage: blocked, child: widget.child),
        if (s == null)
          const ColoredBox(
            color: AppTokens.background,
            child: Center(child: CircularProgressIndicator()),
          )
        else if (blocked)
          PopScope(
            canPop: false,
            child: GpsGateScreen(
              state: s,
              onEnable: () => _act(
                s == GpsGateState.serviceOff
                    ? _service.openLocationSettings
                    : _service.requestPermission,
              ),
              onSettings: () => _act(_service.openAppSettings),
              onPrecise: () => _act(_service.requestPermission),
              onRetry: _refresh,
            ),
          ),
      ],
    );
    // Tombol kembali Android: gate berada di luar Navigator sehingga PopScope saja tidak menahannya.
    // Di bawah Router (MaterialApp.router) pakai BackButtonListener agar kembali tidak mem-pop halaman di bawah gate.
    if (Router.maybeOf(context) == null) return stack;
    return BackButtonListener(
      onBackButtonPressed: () async => blocked,
      child: stack,
    );
  }
}

/// Layar gate: satu aksi utama per layar; teks id-ID (design.md Screens).
class GpsGateScreen extends StatelessWidget {
  const GpsGateScreen({
    super.key,
    required this.state,
    required this.onEnable,
    required this.onSettings,
    required this.onPrecise,
    required this.onRetry,
  });

  final GpsGateState state;
  final VoidCallback onEnable;
  final VoidCallback onSettings;
  final VoidCallback onPrecise;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final text = GpsGateTexts.forState(state);
    final theme = Theme.of(context);
    final (rootId, icon) = switch (state) {
      GpsGateState.mockBlocked => ('gps_gate_mock_block', Icons.location_off),
      GpsGateState.unsupported => (
        'gps_gate_unsupported',
        Icons.location_disabled,
      ),
      _ => ('gps_gate_root', Icons.location_on_outlined),
    };
    return Material(
      color: AppTokens.background,
      child: SafeArea(
        child: Semantics(
          identifier: rootId,
          container: true,
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Icon(icon, size: 56, color: AppTokens.primary),
                const SizedBox(height: 24),
                Text(
                  text,
                  textAlign: TextAlign.center,
                  style: theme.textTheme.titleMedium,
                ),
                const SizedBox(height: 24),
                ..._actions(context),
              ],
            ),
          ),
        ),
      ),
    );
  }

  List<Widget> _actions(BuildContext context) {
    Widget button(String id, String label, VoidCallback onTap) => Semantics(
      identifier: id,
      button: true,
      child: FilledButton(
        onPressed: onTap,
        style: FilledButton.styleFrom(
          minimumSize: const Size.fromHeight(AppTokens.touchMin),
        ),
        child: Text(label),
      ),
    );
    switch (state) {
      case GpsGateState.serviceOff:
      case GpsGateState.permissionDenied:
        return [
          button('gps_gate_enable_button', GpsGateTexts.enableButton, onEnable),
        ];
      case GpsGateState.permissionDeniedForever:
        return [
          button(
            'gps_gate_settings_button',
            GpsGateTexts.settingsButton,
            onSettings,
          ),
        ];
      case GpsGateState.approximateOnly:
        return [
          button(
            'gps_gate_precise_button',
            GpsGateTexts.preciseButton,
            onPrecise,
          ),
        ];
      case GpsGateState.accuracyLow:
        return [
          Semantics(
            identifier: 'gps_gate_accuracy_warning',
            container: true,
            child: Text(
              GpsGateTexts.accuracyWarning,
              textAlign: TextAlign.center,
              style: const TextStyle(color: AppTokens.warning),
            ),
          ),
          const SizedBox(height: 16),
          button('gps_gate_retry_button', 'Coba Lagi', onRetry),
        ];
      case GpsGateState.mockBlocked:
        return [
          button('gps_gate_mock_help_button', 'Cara Mematikan', () {
            showDialog<void>(
              context: context,
              builder: (c) => AlertDialog(
                content: const Text(
                  'Buka Pengaturan > Opsi Pengembang > Pilih aplikasi lokasi palsu, lalu pilih "Tidak ada".',
                ),
                actions: [
                  TextButton(
                    onPressed: () => Navigator.of(c).pop(),
                    child: const Text('Tutup'),
                  ),
                ],
              ),
            );
          }),
        ];
      case GpsGateState.unsupported:
      case GpsGateState.open:
        return const [];
    }
  }
}
