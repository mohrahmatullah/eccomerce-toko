/// Model pesanan penjual (order-lifecycle-handover). Angka, status, dan jarak hasil server.
library;

const statusLabels = <String, String>{
  'PENDING_SELLER': 'Menunggu respons Anda',
  'ACCEPTED': 'Diterima',
  'PREPARING': 'Disiapkan',
  'OUT_FOR_DELIVERY': 'Sedang diantar',
  'DELIVERED_PAID': 'Terkirim',
  'COMPLETED': 'Selesai',
  'REJECTED_BY_SELLER': 'Ditolak',
  'CANCELLED_BY_BUYER': 'Dibatalkan pembeli',
  'CANCELLED_BY_SELLER': 'Dibatalkan penjual',
  'AUTO_CANCELLED': 'Dibatalkan otomatis',
  'DELIVERY_FAILED': 'Gagal diantar',
  'DISPUTED': 'Sengketa',
  'REFUNDED': 'Dikembalikan',
};
String statusLabel(String s) => statusLabels[s] ?? s;

const rejectReasons = <String, String>{
  'OUT_OF_STOCK': 'Stok habis',
  'TOO_FAR': 'Terlalu jauh',
  'STORE_BUSY': 'Toko sibuk',
  'OTHER': 'Lainnya',
};

const cancelReasons = <String, String>{
  'OUT_OF_STOCK': 'Stok habis',
  'BUYER_UNREACHABLE': 'Pembeli tidak bisa dihubungi',
  'ADDRESS_INVALID': 'Alamat tidak valid',
  'STORE_CLOSED': 'Toko tutup',
  'OTHER': 'Lainnya',
};

String rupiah(int n) {
  final s = n.abs().toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write('.');
    b.write(s[i]);
  }
  return 'Rp ${n < 0 ? '-' : ''}$b';
}

String formatQty(double q) =>
    (q == q.roundToDouble() ? q.toInt().toString() : q.toString()).replaceAll(
      '.',
      ',',
    );

class OrderRow {
  const OrderRow({
    required this.id,
    required this.code,
    required this.status,
    required this.version,
    required this.total,
    required this.itemsCount,
    this.expiresAt,
  });
  factory OrderRow.fromJson(Map<String, dynamic> j) => OrderRow(
    id: j['id'] as String,
    code: j['order_code'] as String,
    status: j['status'] as String,
    version: (j['version'] as num).toInt(),
    total: (j['total_amount'] as num).toInt(),
    itemsCount: (j['items_count'] as num).toInt(),
    expiresAt: j['expires_at'] == null
        ? null
        : DateTime.parse(j['expires_at'] as String),
  );
  final String id;
  final String code;
  final String status;
  final int version;
  final int total;
  final int itemsCount;
  final DateTime? expiresAt;
}

class LineItem {
  const LineItem(this.name, this.unit, this.qty);
  final String name;
  final String unit;
  final double qty;
}

class HandoverState {
  const HandoverState({
    required this.attemptsLeft,
    required this.expiresAt,
    this.lockedUntil,
  });
  factory HandoverState.fromJson(Map<String, dynamic> j) => HandoverState(
    attemptsLeft: (j['attempts_left'] as num).toInt(),
    expiresAt: DateTime.parse(j['expires_at'] as String),
    lockedUntil: j['locked_until'] == null
        ? null
        : DateTime.parse(j['locked_until'] as String),
  );
  final int attemptsLeft;
  final DateTime expiresAt;
  final DateTime? lockedUntil;
}

class OrderDetail {
  const OrderDetail({
    required this.row,
    required this.recipientName,
    required this.phone,
    required this.address,
    required this.items,
    required this.waitedMinutes,
    required this.minWaitMinutes,
    this.handover,
    this.deliveryLat,
    this.deliveryLng,
  });
  factory OrderDetail.fromJson(Map<String, dynamic> j) => OrderDetail(
    row: OrderRow.fromJson(j),
    recipientName: (j['recipient_name'] as String?) ?? '',
    phone:
        (j['recipient_phone'] as String?) ??
        (j['recipient_phone_masked'] as String?) ??
        '',
    address:
        (j['address_text'] as String?) ??
        (j['address_summary'] as String?) ??
        '',
    items: [
      for (final i in j['items'] as List)
        LineItem(
          (i as Map<String, dynamic>)['product_name'] as String,
          i['unit'] as String,
          (i['qty'] as num).toDouble(),
        ),
    ],
    waitedMinutes: (j['waited_minutes'] as num?)?.toInt(),
    minWaitMinutes: (j['delivery_failed_min_wait_min'] as num?)?.toInt() ?? 15,
    deliveryLat:
        ((j['delivery_point'] as Map<String, dynamic>?)?['lat'] as num?)
            ?.toDouble(),
    deliveryLng:
        ((j['delivery_point'] as Map<String, dynamic>?)?['lng'] as num?)
            ?.toDouble(),
    handover: j['handover'] == null
        ? null
        : HandoverState.fromJson(j['handover'] as Map<String, dynamic>),
  );
  final OrderRow row;
  final String recipientName;
  final String phone;
  final String address;
  final List<LineItem> items;
  final int? waitedMinutes;
  final int minWaitMinutes;
  final HandoverState? handover;

  /// Titik antar; server hanya mengirimnya sejak ACCEPTED (sebelumnya penjual hanya melihat jarak).
  final double? deliveryLat;
  final double? deliveryLng;
  bool get hasDeliveryPoint => deliveryLat != null && deliveryLng != null;

  String get status => row.status;

  /// Sisa menit sebelum "Gagal" boleh ditekan; 0 bila sudah boleh. Belum tiba di titik antar = tunggu penuh.
  int get failedWaitLeft {
    final w = waitedMinutes ?? 0;
    return w >= minWaitMinutes ? 0 : minWaitMinutes - w;
  }
}
