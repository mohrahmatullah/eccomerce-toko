/// Ringkasan dashboard penjual (GET /seller/dashboard).
class Dashboard {
  const Dashboard({
    required this.storeStatus,
    required this.ordersToday,
    required this.cashToday,
    required this.acceptRate,
    required this.rating,
    required this.activeStrikes,
    required this.warnings,
  });

  factory Dashboard.fromJson(Map<String, dynamic> j) => Dashboard(
    storeStatus: j['store_status'] as String? ?? 'NONE',
    ordersToday: (j['orders_today'] as num?)?.toInt() ?? 0,
    cashToday: (j['cash_today'] as num?)?.toInt() ?? 0,
    acceptRate: (j['accept_rate'] as num?)?.toDouble(),
    rating: (j['rating'] as num?)?.toDouble(),
    activeStrikes: (j['active_strikes'] as num?)?.toInt() ?? 0,
    warnings: [
      for (final w in (j['warnings'] as List? ?? const []))
        (w as Map<String, dynamic>)['message'] as String? ??
            w['code'] as String,
    ],
  );

  final String storeStatus;
  final int ordersToday;
  final int cashToday;
  final double? acceptRate;
  final double? rating;
  final int activeStrikes;
  final List<String> warnings;
}
