import 'package:buyer/core/gate/gate_providers.dart';

/// Gerbang palsu: tanpa versi minimum dan tanpa persetujuan tertunda (kecuali diatur).
class FakeGateApi implements GateApi {
  String? min;
  ConsentInfo info = const ConsentInfo(
    required: false,
    tosVersion: '1',
    privacyVersion: '1',
    tosAccepted: '1',
    privacyAccepted: '1',
  );
  final accepted = <(String, String)>[];

  FakeGateApi.requiring()
    : info = const ConsentInfo(
        required: true,
        tosVersion: '1',
        privacyVersion: '2',
        tosAccepted: '1',
        privacyAccepted: '1',
      );
  FakeGateApi();

  @override
  Future<String?> minVersion() async => min;

  @override
  Future<ConsentInfo> consents() async => info;

  @override
  Future<void> accept(String kind, String version) async {
    accepted.add((kind, version));
    info = ConsentInfo(
      required: false,
      tosVersion: info.tosVersion,
      privacyVersion: info.privacyVersion,
      tosAccepted: kind == 'TOS' ? version : info.tosAccepted,
      privacyAccepted: kind == 'PRIVACY' ? version : info.privacyAccepted,
    );
  }
}
