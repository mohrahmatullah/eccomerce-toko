import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/location/gps_gate.dart';
import '../../core/location/gps_gate_host.dart';
import '../../core/location/location_check_api.dart';
import '../../core/location/mock_detector.dart';
import '../../core/network/connectivity.dart';
import '../../core/providers.dart';

/// Layar uji GPS penjual, hanya build `dev` (SEC-14): mengirim fix ke rute `GpsGuard` uji.
class SellerGpsProbe extends ConsumerStatefulWidget {
  const SellerGpsProbe({super.key, this.api, this.mock});

  /// Disuntikkan oleh tes; bawaan memakai Dio aplikasi.
  final LocationCheckApi? api;
  final MockDetector? mock;

  @override
  ConsumerState<SellerGpsProbe> createState() => _SellerGpsProbeState();
}

enum _Probe { idle, verifying, ok, blocked }

class _SellerGpsProbeState extends ConsumerState<SellerGpsProbe> {
  _Probe _state = _Probe.idle;
  String _detail = '';

  Future<void> _run() async {
    setState(() {
      _state = _Probe.verifying;
      _detail = '';
    });
    try {
      final fix = await ref.read(locationServiceProvider).currentFix();
      if (fix == null) {
        setState(() {
          _state = _Probe.blocked;
          _detail = 'Lokasi belum tersedia. Coba lagi.';
        });
        return;
      }
      final signals = await (widget.mock ?? MockDetector()).clientSignals();
      final api =
          widget.api ??
          LocationCheckApi(ref.read(dioProvider), path: '/_test/gps-guarded');
      final res = await api.check(
        lat: fix.lat,
        lng: fix.lng,
        accuracyM: fix.accuracyM,
        isMock: fix.isMock,
        clientSignals: signals,
      );
      setState(() {
        _state = res.ok ? _Probe.ok : _Probe.blocked;
        _detail = res.ok ? GpsGateTexts.verified : (res.reason ?? 'Ditolak');
      });
    } on Object catch (e) {
      setState(() {
        _state = _Probe.blocked;
        _detail = _message(e);
      });
    }
  }

  String _message(Object e) {
    final text = e.toString();
    if (text.contains('MOCK_LOCATION_DETECTED')) return GpsGateTexts.mockBlock;
    if (text.contains('INTEGRITY_FAILED')) return 'Verifikasi perangkat gagal.';
    return 'Pemeriksaan lokasi gagal.';
  }

  @override
  Widget build(BuildContext context) {
    final offline = isOffline(ref);
    // Komponen gate yang sama dengan titik toko/dispatch/deliver: aksi terkunci sampai lokasi lolos.
    return GpsGateHost(
      child: Scaffold(
        appBar: AppBar(title: const Text('Uji GPS (dev)')),
        body: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Semantics(
                identifier: 'seller_gps_probe_run_button',
                button: true,
                child: FilledButton(
                  onPressed: offline || _state == _Probe.verifying
                      ? null
                      : _run,
                  child: Text(
                    _state == _Probe.verifying ? 'Memeriksa...' : 'Jalankan',
                  ),
                ),
              ),
              const SizedBox(height: 16),
              Semantics(
                identifier: 'seller_gps_probe_result',
                container: true,
                child: Text(_detail),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
