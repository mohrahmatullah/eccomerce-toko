import 'dart:async';

import 'package:seller/core/location/gps_gate.dart';
import 'package:seller/core/location/location_service.dart';

/// Layanan lokasi palsu untuk tes: status dapat diubah dan memancarkan perubahan.
class FakeLocationService implements LocationService {
  FakeLocationService([LocationSnapshot? initial]) : snap = initial ?? open;

  static const open = LocationSnapshot(
    hasProvider: true,
    serviceEnabled: true,
    permission: LocationPermissionLevel.precise,
    accuracyM: 8,
  );

  LocationSnapshot snap;
  DeviceFix? fix = const DeviceFix(
    lat: -6.2001,
    lng: 106.8166,
    accuracyM: 8.5,
    isMock: false,
  );
  final _changes = StreamController<void>.broadcast();
  final calls = <String>[];

  void set(LocationSnapshot s) {
    snap = s;
    _changes.add(null);
  }

  @override
  Stream<void> get changes => _changes.stream;
  @override
  Future<LocationSnapshot> snapshot() async => snap;
  @override
  Future<DeviceFix?> currentFix() async => fix;
  @override
  Future<void> requestPermission() async => calls.add('request');
  @override
  Future<void> openAppSettings() async => calls.add('appSettings');
  @override
  Future<void> openLocationSettings() async => calls.add('locationSettings');
}
