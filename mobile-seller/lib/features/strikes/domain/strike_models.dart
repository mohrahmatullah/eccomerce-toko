/// Baris strike toko (GET /seller/strikes).
class StrikeRow {
  const StrikeRow({
    required this.id,
    required this.code,
    required this.createdAt,
    required this.expiresAt,
    required this.active,
  });

  factory StrikeRow.fromJson(Map<String, dynamic> j) => StrikeRow(
    id: j['id'] as String,
    code: j['code'] as String,
    createdAt: DateTime.parse(j['created_at'] as String),
    expiresAt: DateTime.parse(j['expires_at'] as String),
    active: j['active'] == true,
  );

  final String id;
  final String code;
  final DateTime createdAt;
  final DateTime expiresAt;
  final bool active;
}

class StrikeSummary {
  const StrikeSummary({required this.items, required this.warning});

  factory StrikeSummary.fromJson(Map<String, dynamic> j) => StrikeSummary(
    items: [
      for (final s in j['items'] as List)
        StrikeRow.fromJson(s as Map<String, dynamic>),
    ],
    warning: j['warning'] == true,
  );

  final List<StrikeRow> items;
  final bool warning;
}

const strikeLabels = {
  'SELLER_TIMEOUT': 'Tidak merespons pesanan',
  'SELLER_CANCEL': 'Pembatalan oleh penjual',
  'SELLER_NOT_DISPATCHED': 'Pesanan tidak dikirim',
  'MOCK_GPS': 'Lokasi palsu terdeteksi',
};

/// `02 Mar 2027` di zona WIB.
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
