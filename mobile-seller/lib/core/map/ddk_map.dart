import 'package:flutter_map/flutter_map.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';
import 'map_config.dart';
import 'map_math.dart';

/// Peta bersama: tile, lingkaran radius, penanda, atribusi, tombol pusatkan, dan pesan saat tile gagal.
/// Kamera berpindah instan (tanpa animasi) sehingga menghormati reduce-motion.
class DdkMap extends StatefulWidget {
  const DdkMap({
    super.key,
    required this.semanticsId,
    required this.center,
    this.radiusM,
    this.circleRadiusM,
    this.markers = const [],
    this.controller,
    this.onPositionChanged,
    this.onShowList,
    this.onTap,
    this.interactive = true,
    this.showCenterDot = true,
    this.circleCenter,
    this.overlay,
    this.initialZoom = 14,
    this.label = 'Peta',
  });

  final String semanticsId;
  final LatLng center;
  final double? radiusM;

  /// Gambar lingkaran tanpa memaksa kamera memuat seluruhnya (pemilih pin).
  final double? circleRadiusM;
  final List<Marker> markers;
  final MapController? controller;
  final void Function(LatLng center, bool byUser)? onPositionChanged;
  final VoidCallback? onShowList;
  final VoidCallback? onTap;
  final bool interactive;
  final bool showCenterDot;

  /// Pusat lingkaran radius bila berbeda dari `center` (pemilih pin: lingkaran mengikuti pin).
  final LatLng? circleCenter;

  /// Widget di tengah peta yang tidak ikut bergeser (pin pemilih).
  final Widget? overlay;
  final double initialZoom;
  final String label;

  @override
  State<DdkMap> createState() => _DdkMapState();
}

class _DdkMapState extends State<DdkMap> {
  late final MapController _own = MapController();
  MapController get _c => widget.controller ?? _own;
  var _tileFailed = false;

  @override
  void dispose() {
    _own.dispose();
    super.dispose();
  }

  void _onTileError() {
    if (_tileFailed) return;
    Future.microtask(() {
      if (mounted) setState(() => _tileFailed = true);
    });
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.radiusM;
    final circleR = widget.circleRadiusM ?? r;
    final options = MapOptions(
      initialCenter: widget.center,
      initialZoom: widget.initialZoom,
      initialCameraFit: r == null
          ? null
          : CameraFit.bounds(
              bounds: boundsForRadius(widget.center, r),
              padding: const EdgeInsets.all(24),
            ),
      minZoom: 3,
      maxZoom: 19,
      onTap: widget.onTap == null ? null : (_, _) => widget.onTap!(),
      onPositionChanged: widget.onPositionChanged == null
          ? null
          : (camera, byUser) =>
                widget.onPositionChanged!(camera.center, byUser),
      interactionOptions: InteractionOptions(
        flags: widget.interactive
            ? InteractiveFlag.all & ~InteractiveFlag.rotate
            : InteractiveFlag.none,
      ),
    );
    return Semantics(
      identifier: widget.semanticsId,
      container: true,
      label: widget.label,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(12),
        child: Stack(
          children: [
            FlutterMap(
              mapController: _c,
              options: options,
              children: [
                TileLayer(
                  urlTemplate: mapTileUrl,
                  userAgentPackageName: mapUserAgentPackage,
                  tileProvider: debugTileProvider,
                  errorTileCallback: (_, _, _) => _onTileError(),
                ),
                if (circleR != null)
                  CircleLayer(
                    circles: [
                      CircleMarker(
                        point: widget.circleCenter ?? widget.center,
                        radius: circleR,
                        useRadiusInMeter: true,
                        color: AppTokens.brand.withValues(alpha: 0.14),
                        borderColor: AppTokens.primary,
                        borderStrokeWidth: 2,
                      ),
                    ],
                  ),
                if (widget.showCenterDot)
                  MarkerLayer(
                    markers: [
                      Marker(
                        point: widget.center,
                        width: 22,
                        height: 22,
                        child: Semantics(
                          identifier: 'map_user_dot',
                          label: 'Lokasi Anda',
                          child: Container(
                            decoration: BoxDecoration(
                              color: AppTokens.info,
                              shape: BoxShape.circle,
                              border: Border.all(color: Colors.white, width: 3),
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                MarkerLayer(
                  markers: widget.markers,
                  alignment: Alignment.center,
                ),
                SimpleAttributionLayer(
                  backgroundColor: const Color(0xCCFFFFFF),
                  builder: (_) => const Padding(
                    padding: EdgeInsets.symmetric(horizontal: 4, vertical: 1),
                    child: Text(mapAttribution, style: TextStyle(fontSize: 11)),
                  ),
                ),
              ],
            ),
            if (widget.overlay != null)
              Positioned.fill(
                child: IgnorePointer(child: Center(child: widget.overlay)),
              ),
            Positioned(
              right: 8,
              bottom: 28,
              child: Semantics(
                identifier: 'map_recenter_button',
                child: FloatingActionButton.small(
                  heroTag: null,
                  tooltip: 'Pusatkan peta',
                  onPressed: () => _c.move(widget.center, widget.initialZoom),
                  child: const Icon(Icons.my_location),
                ),
              ),
            ),
            if (_tileFailed)
              Positioned(
                left: 8,
                right: 8,
                top: 8,
                child: Semantics(
                  identifier: 'map_tile_error',
                  container: true,
                  child: Material(
                    color: AppTokens.warningSoft,
                    borderRadius: BorderRadius.circular(8),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      child: Row(
                        children: [
                          const Expanded(
                            child: Text('Peta tidak dapat dimuat.'),
                          ),
                          if (widget.onShowList != null)
                            TextButton(
                              onPressed: widget.onShowList,
                              child: const Text('Lihat daftar'),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
