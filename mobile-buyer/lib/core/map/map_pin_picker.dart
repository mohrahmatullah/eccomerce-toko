import 'package:flutter_map/flutter_map.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';
import 'ddk_map.dart';

/// Pemilih titik: pin tetap di tengah, peta digeser di bawahnya. Lingkaran radius (opsional) mengikuti pin.
/// Koordinat ditampilkan sebagai teks agar dapat dibaca tanpa peta (aksesibilitas).
class MapPinPicker extends StatefulWidget {
  const MapPinPicker({
    super.key,
    required this.semanticsId,
    required this.initial,
    required this.onChanged,
    this.radiusM,
    this.onUseMyLocation,
    this.useMyLocationId = 'use_my_location',
    this.height = 260,
    this.label = 'Pilih titik di peta',
  });

  final String semanticsId;
  final LatLng initial;
  final ValueChanged<LatLng> onChanged;
  final double? radiusM;

  /// Mengembalikan titik GPS valid, atau null (ditolak/mock/gagal; pemanggil menampilkan pesannya).
  final Future<LatLng?> Function()? onUseMyLocation;
  final String useMyLocationId;
  final double height;
  final String label;

  @override
  State<MapPinPicker> createState() => _MapPinPickerState();
}

class _MapPinPickerState extends State<MapPinPicker> {
  final _controller = MapController();
  late LatLng _pin = widget.initial;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _set(LatLng p) {
    setState(() => _pin = p);
    widget.onChanged(p);
  }

  Future<void> _useMine() async {
    final p = await widget.onUseMyLocation!();
    if (p == null || !mounted) return;
    _controller.move(p, 16);
    _set(p);
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SizedBox(
          height: widget.height,
          child: DdkMap(
            semanticsId: widget.semanticsId,
            label: widget.label,
            center: widget.initial,
            controller: _controller,
            radiusM: null,
            circleCenter: _pin,
            showCenterDot: false,
            initialZoom: 16,
            onPositionChanged: (c, byUser) {
              if (byUser) _set(c);
            },
            overlay: const Padding(
              padding: EdgeInsets.only(bottom: 38),
              child: Icon(
                Icons.location_on,
                size: 44,
                color: AppTokens.primary,
              ),
            ),
            circleRadiusM: widget.radiusM,
          ),
        ),
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Semantics(
            identifier: '${widget.semanticsId}_coords',
            child: Text(
              'Titik: ${_pin.latitude.toStringAsFixed(5)}, ${_pin.longitude.toStringAsFixed(5)}',
              style: const TextStyle(fontSize: 12),
            ),
          ),
        ),
        if (widget.onUseMyLocation != null)
          Semantics(
            identifier: widget.useMyLocationId,
            child: OutlinedButton.icon(
              onPressed: _useMine,
              icon: const Icon(Icons.my_location),
              label: const Text('Gunakan lokasi saya'),
            ),
          ),
      ],
    );
  }
}
