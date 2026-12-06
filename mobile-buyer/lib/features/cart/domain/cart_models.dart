/// Model keranjang, alamat, quote, dan order (BUY-CART-01, BUY-CHK-01..03). Semua angka hasil server.
library;

String formatQty(double q) =>
    (q == q.roundToDouble() ? q.toInt().toString() : q.toString()).replaceAll(
      '.',
      ',',
    );

String rupiah(int n) {
  final s = n.abs().toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write('.');
    b.write(s[i]);
  }
  return 'Rp ${n < 0 ? '-' : ''}$b';
}

class CartLine {
  const CartLine({
    required this.productId,
    required this.name,
    required this.unit,
    required this.unitPrice,
    required this.qty,
    required this.lineTotal,
    required this.available,
  });

  factory CartLine.fromJson(Map<String, dynamic> j) => CartLine(
    productId: j['product_id'] as String,
    name: j['name'] as String,
    unit: j['unit'] as String,
    unitPrice: (j['unit_price'] as num).toInt(),
    qty: (j['qty'] as num).toDouble(),
    lineTotal: (j['line_total'] as num).toInt(),
    available: j['available'] == true,
  );

  final String productId;
  final String name;
  final String unit;
  final int unitPrice;
  final double qty;
  final int lineTotal;
  final bool available;
}

class Cart {
  const Cart({
    this.storeId,
    this.storeName,
    this.lines = const [],
    this.subtotal = 0,
    this.allAvailable = true,
  });

  factory Cart.fromJson(Map<String, dynamic> j) {
    final store = j['store'] as Map<String, dynamic>?;
    return Cart(
      storeId: store?['id'] as String?,
      storeName: store?['name'] as String?,
      lines: [
        for (final i in j['items'] as List)
          CartLine.fromJson(i as Map<String, dynamic>),
      ],
      subtotal: (j['subtotal'] as num).toInt(),
      allAvailable: j['all_available'] != false,
    );
  }

  final String? storeId;
  final String? storeName;
  final List<CartLine> lines;
  final int subtotal;
  final bool allAvailable;
  bool get isEmpty => lines.isEmpty;
}

class SavedAddress {
  const SavedAddress({
    required this.id,
    required this.label,
    required this.recipientName,
    required this.addressText,
    required this.lat,
    required this.lng,
  });

  factory SavedAddress.fromJson(Map<String, dynamic> j) => SavedAddress(
    id: j['id'] as String,
    label: j['label'] as String,
    recipientName: j['recipient_name'] as String,
    addressText: j['address_text'] as String,
    lat: (j['lat'] as num).toDouble(),
    lng: (j['lng'] as num).toDouble(),
  );

  final String id;
  final String label;
  final String recipientName;
  final String addressText;
  final double lat;
  final double lng;
}

/// Alasan eligibility dari server -> teks id-ID (design.md Errors).
/// `09 Des 2026` di zona WIB (dipakai banner blokir COD).
String idDate(DateTime t) {
  const m = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'Mei',
    'Jun',
    'Jul',
    'Agu',
    'Sep',
    'Okt',
    'Nov',
    'Des',
  ];
  final d = t.toUtc().add(const Duration(hours: 7));
  return '${d.day.toString().padLeft(2, '0')} ${m[d.month - 1]} ${d.year}';
}

const eligibilityTexts = {
  'OUT_OF_RADIUS': 'Alamat antar di luar jangkauan toko.',
  'STORE_CLOSED': 'Toko sedang tutup.',
  'BELOW_MIN_ORDER': 'Pesanan di bawah minimum order toko.',
  'COD_LIMIT_EXCEEDED': 'Total melebihi batas COD akun Anda.',
  'ITEM_UNAVAILABLE': 'Ada produk yang tidak tersedia.',
  'INSUFFICIENT_STOCK': 'Stok tidak mencukupi.',
  'COD_BLOCKED': 'COD Anda diblokir sementara.',
};

class Quote {
  const Quote({
    required this.id,
    required this.subtotal,
    required this.deliveryFee,
    required this.total,
    required this.distanceM,
    required this.codLimit,
    required this.mismatch,
    required this.eligible,
    required this.reasons,
    this.codBlockedUntil,
  });

  factory Quote.fromJson(Map<String, dynamic> j) {
    final e = j['eligibility'] as Map<String, dynamic>;
    return Quote(
      id: j['quote_id'] as String,
      subtotal: (j['subtotal'] as num).toInt(),
      deliveryFee: (j['delivery_fee'] as num).toInt(),
      total: (j['total_amount'] as num).toInt(),
      distanceM: (j['distance_m'] as num).toInt(),
      codLimit: (j['cod_limit'] as num).toInt(),
      mismatch: j['address_gps_mismatch'] == true,
      eligible: e['eligible'] == true,
      reasons: [for (final r in e['reasons'] as List) '$r'],
      codBlockedUntil: e['cod_blocked_until'] == null
          ? null
          : DateTime.parse(e['cod_blocked_until'] as String),
    );
  }

  final String id;
  final int subtotal;
  final int deliveryFee;
  final int total;
  final int distanceM;
  final int codLimit;
  final bool mismatch;
  final bool eligible;
  final List<String> reasons;

  /// Blokir COD aktif sampai waktu ini (strike); null bila tidak diblokir.
  final DateTime? codBlockedUntil;
}

class PlacedOrder {
  const PlacedOrder({
    required this.id,
    required this.code,
    required this.total,
    required this.expiresAt,
  });

  factory PlacedOrder.fromJson(Map<String, dynamic> j) => PlacedOrder(
    id: j['order_id'] as String,
    code: j['order_code'] as String,
    total: (j['total_amount'] as num).toInt(),
    expiresAt: DateTime.parse(j['expires_at'] as String),
  );

  final String id;
  final String code;
  final int total;
  final DateTime expiresAt;
}
