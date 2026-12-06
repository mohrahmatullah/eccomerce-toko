/// Model sengketa sisi penjual (disputes-refunds). Semua status dan tenggat hasil server.
library;

const reasonLabels = <String, String>{
  'NOT_RECEIVED': 'Barang tidak diterima',
  'WRONG_ITEM': 'Barang tidak sesuai',
  'DAMAGED': 'Barang rusak',
  'QUANTITY_SHORT': 'Jumlah kurang',
  'QUALITY_BAD': 'Kualitas buruk',
  'OVERCHARGED': 'Harga tidak sesuai',
  'DELIVERY_FAILED_CONTEST': 'Sanggahan gagal antar',
  'OTHER': 'Lainnya',
};

const statusLabels = <String, String>{
  'OPEN': 'Menunggu tanggapan Anda',
  'SELLER_RESPONDED': 'Menunggu mediasi',
  'UNDER_REVIEW': 'Sedang ditinjau mediator',
  'RESOLVED_REFUND': 'Refund disetujui',
  'RESOLVED_REJECTED': 'Komplain ditolak',
  'RESOLVED_DELIVERY_FAILED': 'Pengantaran gagal dinyatakan sah',
};

const refundLabels = <String, String>{
  'PENDING': 'Menunggu Anda membayar',
  'SELLER_CLAIMS_PAID': 'Menunggu konfirmasi pembeli',
  'CONFIRMED_BY_BUYER': 'Refund diterima pembeli',
  'FORCED_BY_ADMIN': 'Diselesaikan mediator',
  'DEFAULTED': 'Refund gagal dibayar',
};

String statusLabel(String s) => statusLabels[s] ?? s;

class RefundInfo {
  const RefundInfo({
    required this.id,
    required this.status,
    required this.amount,
    required this.reported,
  });
  factory RefundInfo.fromJson(Map<String, dynamic> j) => RefundInfo(
    id: j['id'] as String,
    status: j['status'] as String,
    amount: (j['amount'] as num).toInt(),
    reported: j['buyer_reported_not_received'] == true,
  );
  final String id;
  final String status;
  final int amount;
  final bool reported;
  bool get canMarkPaid => status == 'PENDING';
}

class Dispute {
  const Dispute({
    required this.id,
    required this.orderCode,
    required this.reason,
    required this.description,
    required this.requestedAmount,
    required this.status,
    required this.sellerAwaiting,
    required this.sellerDeadline,
    required this.returnRequired,
    required this.returnStatus,
    this.refund,
    this.messages = const [],
  });
  factory Dispute.fromJson(Map<String, dynamic> j) => Dispute(
    id: j['id'] as String,
    orderCode: j['order_code'] as String,
    reason: j['reason'] as String,
    description: j['description'] as String,
    requestedAmount: (j['requested_amount'] as num).toInt(),
    status: j['status'] as String,
    sellerAwaiting: j['seller_awaiting'] == true,
    sellerDeadline: DateTime.parse(j['seller_deadline_at'] as String),
    returnRequired: j['return_required'] == true,
    returnStatus: (j['return_status'] as String?) ?? 'NONE',
    refund: j['refund'] == null
        ? null
        : RefundInfo.fromJson(j['refund'] as Map<String, dynamic>),
    messages: [
      for (final m in (j['messages'] as List? ?? const []))
        '${(m as Map<String, dynamic>)['role']}: ${m['body']}',
    ],
  );

  final String id;
  final String orderCode;
  final String reason;
  final String description;
  final int requestedAmount;
  final String status;
  final bool sellerAwaiting;
  final DateTime sellerDeadline;
  final bool returnRequired;
  final String returnStatus;
  final RefundInfo? refund;
  final List<String> messages;

  bool get canRespond => status == 'OPEN' && sellerAwaiting;
  bool get canPickUpReturn =>
      returnRequired && returnStatus == 'NONE' && status == 'RESOLVED_REFUND';
}

/// Sisa waktu "Xj Ym" (0 bila lewat).
String remaining(DateTime deadline, DateTime now) {
  final d = deadline.difference(now);
  if (d.isNegative) return '0j 0m';
  return '${d.inHours}j ${d.inMinutes % 60}m';
}
