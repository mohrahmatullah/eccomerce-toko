/// Model sengketa pembeli (disputes-refunds). Semua angka dan status hasil server.
library;

const disputeReasons = <String, String>{
  'NOT_RECEIVED': 'Barang tidak diterima',
  'WRONG_ITEM': 'Barang tidak sesuai',
  'DAMAGED': 'Barang rusak',
  'QUANTITY_SHORT': 'Jumlah kurang',
  'QUALITY_BAD': 'Kualitas buruk',
  'OVERCHARGED': 'Harga tidak sesuai',
  'OTHER': 'Lainnya',
};

/// Alasan yang tidak mewajibkan foto (sama dengan server).
const reasonsWithoutPhoto = {'NOT_RECEIVED', 'OVERCHARGED'};

const disputeStatusLabels = <String, String>{
  'OPEN': 'Menunggu tanggapan penjual',
  'SELLER_RESPONDED': 'Menunggu mediasi',
  'UNDER_REVIEW': 'Sedang ditinjau mediator',
  'RESOLVED_REFUND': 'Refund disetujui',
  'RESOLVED_REJECTED': 'Komplain ditolak',
  'RESOLVED_DELIVERY_FAILED': 'Pengantaran gagal dinyatakan sah',
};

String disputeStatusLabel(String s) => disputeStatusLabels[s] ?? s;

const refundStatusLabels = <String, String>{
  'PENDING': 'Menunggu penjual membayar',
  'SELLER_CLAIMS_PAID': 'Penjual menyatakan sudah membayar',
  'CONFIRMED_BY_BUYER': 'Refund diterima',
  'FORCED_BY_ADMIN': 'Diselesaikan mediator',
  'DEFAULTED': 'Penjual gagal membayar',
};

const descriptionMin = 10;
const descriptionMax = 1000;
const maxPhotos = 5;

/// Galat kolom form; `null` = valid. Sama dengan aturan server (`validate_form`).
String? validateDescription(String v) {
  final n = v.trim().runes.length;
  if (n < descriptionMin) return 'Deskripsi minimal 10 karakter.';
  if (n > descriptionMax) return 'Deskripsi maksimal 1000 karakter.';
  return null;
}

class RefundInfo {
  const RefundInfo({
    required this.id,
    required this.status,
    required this.amount,
    required this.dueAt,
    required this.reported,
  });
  factory RefundInfo.fromJson(Map<String, dynamic> j) => RefundInfo(
    id: j['id'] as String,
    status: j['status'] as String,
    amount: (j['amount'] as num).toInt(),
    dueAt: DateTime.parse(j['due_at'] as String).toLocal(),
    reported: j['buyer_reported_not_received'] == true,
  );
  final String id;
  final String status;
  final int amount;
  final DateTime dueAt;
  final bool reported;

  bool get awaitingBuyer => status == 'SELLER_CLAIMS_PAID' && !reported;
}

class DisputeMessage {
  const DisputeMessage({
    required this.id,
    required this.role,
    required this.body,
    required this.mine,
  });
  factory DisputeMessage.fromJson(Map<String, dynamic> j) => DisputeMessage(
    id: (j['id'] as num).toInt(),
    role: j['role'] as String,
    body: j['body'] as String,
    mine: j['mine'] == true,
  );
  final int id;
  final String role;
  final String body;
  final bool mine;
}

class Dispute {
  const Dispute({
    required this.id,
    required this.orderId,
    required this.orderCode,
    required this.reason,
    required this.description,
    required this.requestedAmount,
    required this.status,
    required this.createdAt,
    this.decisionNote,
    this.decisionAmount,
    this.refund,
    this.messages = const [],
  });
  factory Dispute.fromJson(Map<String, dynamic> j) => Dispute(
    id: j['id'] as String,
    orderId: j['order_id'] as String,
    orderCode: j['order_code'] as String,
    reason: j['reason'] as String,
    description: j['description'] as String,
    requestedAmount: (j['requested_amount'] as num).toInt(),
    status: j['status'] as String,
    createdAt: DateTime.parse(j['created_at'] as String).toLocal(),
    decisionNote: j['decision_note'] as String?,
    decisionAmount: (j['decision_amount'] as num?)?.toInt(),
    refund: j['refund'] == null
        ? null
        : RefundInfo.fromJson(j['refund'] as Map<String, dynamic>),
    messages: [
      for (final m in (j['messages'] as List? ?? const []))
        DisputeMessage.fromJson(m as Map<String, dynamic>),
    ],
  );

  final String id;
  final String orderId;
  final String orderCode;
  final String reason;
  final String description;
  final int requestedAmount;
  final String status;
  final DateTime createdAt;
  final String? decisionNote;
  final int? decisionAmount;
  final RefundInfo? refund;
  final List<DisputeMessage> messages;
}

/// Berkas bukti yang dipilih pembeli.
class EvidenceFile {
  const EvidenceFile({
    required this.name,
    required this.mime,
    required this.bytes,
  });
  final String name;
  final String mime;
  final List<int> bytes;
}
