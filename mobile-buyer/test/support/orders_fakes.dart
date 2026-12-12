import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/orders/data/orders_api.dart';
import 'package:buyer/features/orders/data/secure_screen.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart'
    show MapPoint;
import 'package:buyer/features/orders/domain/order_models.dart';

OrderSummary summary(
  String status, {
  String id = 'o1',
  String code = 'DDK-1',
  bool isFinal = false,
}) => OrderSummary(
  id: id,
  code: code,
  status: status,
  total: 30000,
  itemsCount: 1,
  storeName: 'Toko Uji',
  isFinal: isFinal,
);

OrderDetail sampleDetail(
  String status, {
  String impact = 'NONE',
  String? phone = '+628111',
  MapPoint? point,
}) => OrderDetail(
  summary: summary(status),
  timeline: [
    TimelineEntry(to: 'PENDING_SELLER', at: DateTime(2026, 12, 6, 10, 0)),
    if (status != 'PENDING_SELLER')
      TimelineEntry(to: 'ACCEPTED', at: DateTime(2026, 12, 6, 10, 5)),
    if (status == 'PREPARING')
      TimelineEntry(to: 'PREPARING', at: DateTime(2026, 12, 6, 10, 9)),
  ],
  items: const [
    OrderItemLine(name: 'Tomat', unit: 'kg', qty: 1.5, lineTotal: 27000),
  ],
  cancelImpact: impact,
  sellerPhone: phone,
  deliveryPoint: point,
);

class FakeOrdersApi implements OrdersApi {
  List<OrderSummary> rows = [summary('PENDING_SELLER')];
  OrderDetail detailValue = sampleDetail('PREPARING');
  Handover handoverValue = Handover(
    expiresAt: DateTime(2099),
    expired: false,
    warning: 'Jangan berikan PIN sebelum barang diperiksa & dibayar.',
    pin: '482913',
    qrPayload: 'ddk-pin:v1:o1:482913',
  );
  final cancelled = <(String, String)>[];
  var confirmed = 0;
  var handoverCalls = 0;
  ApiException? listError;

  @override
  Future<List<OrderSummary>> list() async {
    if (listError != null) throw listError!;
    return rows;
  }

  @override
  Future<OrderDetail> detail(String id) async => detailValue;

  @override
  Future<void> cancel(String id, String reasonCode) async =>
      cancelled.add((id, reasonCode));

  @override
  Future<Handover> handover(String id) async {
    handoverCalls++;
    return handoverValue;
  }

  @override
  Future<void> confirmReceived(String id) async {
    confirmed++;
    detailValue = sampleDetail('COMPLETED');
  }
}

class RecordingSecureScreen extends SecureScreen {
  RecordingSecureScreen();
  final calls = <String>[];
  @override
  Future<void> enable() async => calls.add('enable');
  @override
  Future<void> disable() async => calls.add('disable');
}
