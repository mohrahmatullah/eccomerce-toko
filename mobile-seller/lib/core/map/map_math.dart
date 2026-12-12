import 'dart:math' as math;

import 'package:flutter_map/flutter_map.dart';
import 'package:latlong2/latlong.dart';

/// Kotak pembatas lingkaran `radiusM` meter di sekitar `c` (perkiraan bola; cukup untuk memuat kamera).
LatLngBounds boundsForRadius(LatLng c, double radiusM) {
  const mPerDeg = 111320.0;
  final dLat = radiusM / mPerDeg;
  final dLng =
      radiusM /
      (mPerDeg * math.max(0.01, math.cos(c.latitude * math.pi / 180)));
  return LatLngBounds(
    LatLng(c.latitude - dLat, c.longitude - dLng),
    LatLng(c.latitude + dLat, c.longitude + dLng),
  );
}
