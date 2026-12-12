import 'package:flutter_map/flutter_map.dart';

/// Sumber tile peta. Bawaan OSM hanya untuk pengembangan; staging dan prod WAJIB mengisi `MAP_TILE_URL`
/// dengan sumber berizin (kebijakan tile OSM melarang pemakaian berat tanpa izin; mobile-maps tasks 0.3).
const mapTileUrl = String.fromEnvironment(
  'MAP_TILE_URL',
  defaultValue: 'https://tile.openstreetmap.org/{z}/{x}/{y}.png',
);

/// Dikirim sebagai User-Agent permintaan tile (kebijakan OSM).
const mapUserAgentPackage = 'com.daridanke.seller';

/// Atribusi wajib selama sumbernya OSM.
const mapAttribution = '© OpenStreetMap contributors';

/// Pengganti penyedia tile untuk tes (mis. yang selalu gagal). Produksi memakai jaringan.
TileProvider? debugTileProvider;
