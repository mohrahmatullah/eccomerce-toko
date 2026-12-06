/// Satu notifikasi penjual (GET /seller/notifications).
class NotificationRow {
  const NotificationRow({
    required this.id,
    required this.title,
    required this.template,
    required this.createdAt,
    required this.read,
    this.orderId,
  });

  factory NotificationRow.fromJson(Map<String, dynamic> j) => NotificationRow(
    id: j['id'].toString(),
    title: j['title'] as String,
    template: j['template'] as String? ?? '',
    orderId: j['order_id'] as String?,
    createdAt: DateTime.parse(j['created_at'] as String),
    read: j['read'] == true,
  );

  final String id;
  final String title;
  final String template;
  final String? orderId;
  final DateTime createdAt;
  final bool read;
}
