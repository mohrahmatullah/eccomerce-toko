/// Model pesanan pembeli (order-lifecycle-handover). Semua angka dan status hasil server.
library;

import '../../discovery/domain/discovery_models.dart' show MapPoint;

const statusLabels = <String, String>{
  'PENDING_SELLER': 'Menunggu penjual',
  'ACCEPTED': 'Diterima',
  'PREPARING': 'Disiapkan',
  'OUT_FOR_DELIVERY': 'Sedang diantar',
  'DELIVERED_PAID': 'Pesanan Diterima Baik',
  'COMPLETED': 'Selesai',
  'REJECTED_BY_SELLER': 'Ditolak penjual',
  'CANCELLED_BY_BUYER': 'Dibatalkan pembeli',
  'CANCELLED_BY_SELLER': 'Dibatalkan penjual',
  'AUTO_CANCELLED': 'Dibatalkan otomatis',
  'DELIVERY_FAILED': 'Gagal diantar',
  'DISPUTED': 'Sengketa',
  'REFUNDED': 'Dikembalikan',
};

String statusLabel(String s) => statusLabels[s] ?? s;

const cancelReasons = <String, String>{
  'CHANGED_MIND': 'Berubah pikiran',
  'WRONG_ORDER': 'Salah pesan',
  'TOO_LONG': 'Terlalu lama',
  'OTHER': 'Lainnya',
};

class OrderSummary {
  const OrderSummary({
    required this.id,
    required this.code,
    required this.status,
    required this.total,
    required this.itemsCount,
    required this.storeName,
    required this.isFinal,
  });

  factory OrderSummary.fromJson(Map<String, dynamic> j) => OrderSummary(
    id: j['id'] as String,
    code: j['order_code'] as String,
    status: j['status'] as String,
    total: (j['total_amount'] as num).toInt(),
    itemsCount: (j['items_count'] as num).toInt(),
    storeName: (j['store'] as Map<String, dynamic>)['name'] as String,
    isFinal: j['is_final'] == true,
  );

  final String id;
  final String code;
  final String status;
  final int total;
  final int itemsCount;
  final String storeName;
  final bool isFinal;
}

class TimelineEntry {
  const TimelineEntry({required this.to, required this.at, this.reason});
  factory TimelineEntry.fromJson(Map<String, dynamic> j) => TimelineEntry(
    to: j['to'] as String,
    at: DateTime.parse(j['at'] as String).toLocal(),
    reason: j['reason'] as String?,
  );
  final String to;
  final DateTime at;
  final String? reason;
}

class OrderItemLine {
  const OrderItemLine({
    required this.name,
    required this.unit,
    required this.qty,
    required this.lineTotal,
  });
  factory OrderItemLine.fromJson(Map<String, dynamic> j) => OrderItemLine(
    name: j['product_name'] as String,
    unit: j['unit'] as String,
    qty: (j['qty'] as num).toDouble(),
    lineTotal: (j['line_total'] as num).toInt(),
  );
  final String name;
  final String unit;
  final double qty;
  final int lineTotal;
}

/// Dampak pembatalan bagi pembeli: `NONE`, `STRIKE`, atau `BLOCKED`.
class OrderDetail {
  const OrderDetail({
    required this.summary,
    required this.timeline,
    required this.items,
    required this.cancelImpact,
    required this.sellerPhone,
    this.freeCancelUntil,
    this.complaintDeadline,
    this.reviewed = false,
    this.deliveryPoint,
  });

  factory OrderDetail.fromJson(Map<String, dynamic> j) => OrderDetail(
    summary: OrderSummary.fromJson(j),
    timeline: [
      for (final t in j['timeline'] as List)
        TimelineEntry.fromJson(t as Map<String, dynamic>),
    ],
    items: [
      for (final i in j['items'] as List)
        OrderItemLine.fromJson(i as Map<String, dynamic>),
    ],
    cancelImpact: (j['cancel_impact'] as String?) ?? 'NONE',
    sellerPhone: j['seller_phone'] as String?,
    reviewed: j['reviewed'] == true,
    deliveryPoint: MapPoint.fromJson(j['delivery_point']),
    freeCancelUntil: j['free_cancel_until'] == null
        ? null
        : DateTime.parse(j['free_cancel_until'] as String),
    complaintDeadline: j['complaint_deadline_at'] == null
        ? null
        : DateTime.parse(j['complaint_deadline_at'] as String),
  );

  final OrderSummary summary;
  final List<TimelineEntry> timeline;
  final List<OrderItemLine> items;
  final String cancelImpact;
  final String? sellerPhone;
  final DateTime? freeCancelUntil;
  final DateTime? complaintDeadline;

  /// Sudah diulas (tombol ulasan disembunyikan).
  final bool reviewed;

  /// Titik antar milik pembeli sendiri (peta detail pesanan).
  final MapPoint? deliveryPoint;

  /// Peta titik antar tampil selama pesanan berjalan sejak ACCEPTED; PIN tidak pernah ada di peta.
  bool get showsMap =>
      deliveryPoint != null &&
      const {'ACCEPTED', 'PREPARING', 'OUT_FOR_DELIVERY'}.contains(status);

  String get status => summary.status;
  bool get canCancel =>
      const {
        'PENDING_SELLER',
        'ACCEPTED',
        'PREPARING',
        'OUT_FOR_DELIVERY',
      }.contains(status) &&
      cancelImpact != 'BLOCKED';

  /// Jendela komplain terbuka bila sudah terkirim dan tenggat belum lewat.
  bool complaintOpen(DateTime now) =>
      status == 'DELIVERED_PAID' &&
      (complaintDeadline == null || !now.isAfter(complaintDeadline!));

  /// Ulasan terbuka setelah barang diterima dan belum pernah diulas (BUY-RVW-01).
  bool get canReview =>
      !reviewed && (status == 'DELIVERED_PAID' || status == 'COMPLETED');
  bool get hasDispute => status == 'DISPUTED' || status == 'REFUNDED';
  bool get whatsappVisible => sellerPhone != null && status != 'PENDING_SELLER';
}

class Handover {
  const Handover({
    required this.expiresAt,
    required this.expired,
    required this.warning,
    this.pin,
    this.qrPayload,
  });
  factory Handover.fromJson(Map<String, dynamic> j) => Handover(
    expiresAt: DateTime.parse(j['expires_at'] as String),
    expired: j['expired'] == true,
    warning: (j['warning'] as String?) ?? '',
    pin: j['pin'] as String?,
    qrPayload: j['qr_payload'] as String?,
  );
  final DateTime expiresAt;
  final bool expired;
  final String warning;
  final String? pin;
  final String? qrPayload;
}
