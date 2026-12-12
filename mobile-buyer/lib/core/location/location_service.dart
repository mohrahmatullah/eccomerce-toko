import 'dart:async';

import 'package:geolocator/geolocator.dart';

import 'gps_gate.dart';
import 'mock_detector.dart';

/// Satu fix GPS beserta penanda mock dari perangkat.
class DeviceFix {
  const DeviceFix({
    required this.lat,
    required this.lng,
    required this.accuracyM,
    required this.isMock,
  });
  final double lat;
  final double lng;
  final double accuracyM;
  final bool isMock;
}

/// Sumber status lokasi perangkat. Antarmuka ini yang diuji; implementasi nyata memakai `geolocator`.
abstract class LocationService {
  Future<LocationSnapshot> snapshot();

  /// Minta izin presisi (juga dipakai untuk meminta ulang dari izin perkiraan).
  Future<void> requestPermission();
  Future<void> openAppSettings();
  Future<void> openLocationSettings();

  /// Fix terkini; `null` bila belum tersedia.
  Future<DeviceFix?> currentFix();

  /// Berubah saat layanan lokasi dinyalakan/dimatikan.
  Stream<void> get changes;
}

class GeolocatorLocationService implements LocationService {
  GeolocatorLocationService({MockDetector? mock})
    : _mock = mock ?? MockDetector();

  final MockDetector _mock;

  /// Android melaporkan `denied` lewat checkPermission walau izin sudah dikunci (USER_FIXED);
  /// hanya hasil requestPermission yang menyebut `deniedForever`, jadi diingat sampai izin diberikan.
  bool _lockedDenied = false;

  @override
  Stream<void> get changes => Geolocator.getServiceStatusStream().map((_) {});

  @override
  Future<LocationSnapshot> snapshot() async {
    final hasProvider = await _mock.hasProvider();
    final enabled = await Geolocator.isLocationServiceEnabled();
    final perm = await Geolocator.checkPermission();
    final level = switch (perm) {
      LocationPermission.denied || LocationPermission.unableToDetermine =>
        _lockedDenied
            ? LocationPermissionLevel.deniedForever
            : LocationPermissionLevel.denied,
      LocationPermission.deniedForever => LocationPermissionLevel.deniedForever,
      _ =>
        await Geolocator.getLocationAccuracy() == LocationAccuracyStatus.reduced
            ? LocationPermissionLevel.approximate
            : LocationPermissionLevel.precise,
    };
    double? accuracy;
    var mock = false;
    if (enabled && level == LocationPermissionLevel.precise) {
      final p = await Geolocator.getLastKnownPosition();
      accuracy = p?.accuracy;
      mock = (p?.isMocked ?? false) || await _mock.isMock();
    }
    return LocationSnapshot(
      hasProvider: hasProvider,
      serviceEnabled: enabled,
      permission: level,
      accuracyM: accuracy,
      isMock: mock,
    );
  }

  @override
  Future<DeviceFix?> currentFix() async {
    try {
      final p = await Geolocator.getCurrentPosition(
        locationSettings: const LocationSettings(
          accuracy: LocationAccuracy.high,
          timeLimit: Duration(seconds: 15),
        ),
      );
      return DeviceFix(
        lat: p.latitude,
        lng: p.longitude,
        accuracyM: p.accuracy,
        isMock: p.isMocked || await _mock.isMock(),
      );
    } on TimeoutException {
      return null;
    }
  }

  @override
  Future<void> requestPermission() async {
    final result = await Geolocator.requestPermission();
    _lockedDenied = result == LocationPermission.deniedForever;
  }

  @override
  Future<void> openAppSettings() async {
    await Geolocator.openAppSettings();
  }

  @override
  Future<void> openLocationSettings() async {
    await Geolocator.openLocationSettings();
  }
}
