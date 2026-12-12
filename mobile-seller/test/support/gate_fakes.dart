import 'package:seller/core/gate/gate_providers.dart';

/// Gerbang palsu tanpa versi minimum (kecuali diatur).
class FakeGateApi implements GateApi {
  String? min;
  @override
  Future<String?> minVersion() async => min;
}
