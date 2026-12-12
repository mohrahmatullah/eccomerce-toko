import 'dart:math' as math;

/// Jarak untuk tampilan: "0,8 km" (1 desimal, koma).
String formatKm(int meters) =>
    '${(meters / 1000).toStringAsFixed(1).replaceAll('.', ',')} km';

String formatRupiah(int v) {
  final s = v.toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write('.');
    b.write(s[i]);
  }
  return 'Rp$b';
}

/// Jarak garis lurus (m) antara dua titik; dipakai memutuskan refresh saat pembeli berpindah.
double haversineM(double lat1, double lng1, double lat2, double lng2) {
  const r = 6371000.0;
  double rad(double d) => d * math.pi / 180;
  final dLat = rad(lat2 - lat1);
  final dLng = rad(lng2 - lng1);
  final a =
      math.pow(math.sin(dLat / 2), 2) +
      math.cos(rad(lat1)) *
          math.cos(rad(lat2)) *
          math.pow(math.sin(dLng / 2), 2);
  return 2 * r * math.asin(math.sqrt(a));
}

/// Refresh otomatis bila GPS berubah lebih dari 200 m (BUY-DISC-01).
const refreshThresholdM = 200.0;
bool movedEnough(double lat1, double lng1, double lat2, double lng2) =>
    haversineM(lat1, lng1, lat2, lng2) > refreshThresholdM;

/// Titik toko untuk peta: sudah dibulatkan server (~100 m); koordinat persis tidak pernah diterima.
class MapPoint {
  const MapPoint(this.lat, this.lng);

  static MapPoint? fromJson(Object? j) => j is Map<String, dynamic>
      ? MapPoint((j['lat'] as num).toDouble(), (j['lng'] as num).toDouble())
      : null;

  Map<String, dynamic> toJson() => {'lat': lat, 'lng': lng};

  final double lat;
  final double lng;
}

class StoreCard {
  const StoreCard({
    required this.id,
    required this.name,
    required this.distanceM,
    required this.rating,
    required this.ratingCount,
    required this.isOpen,
    required this.fee,
    required this.minOrder,
    this.mapPoint,
  });

  factory StoreCard.fromJson(Map<String, dynamic> j) => StoreCard(
    id: j['id'] as String,
    name: j['name'] as String,
    distanceM: (j['distance_m'] as num).toInt(),
    rating: (j['rating_avg'] as num?)?.toDouble(),
    ratingCount: (j['rating_count'] as num?)?.toInt() ?? 0,
    isOpen: j['is_open'] == true,
    fee: (j['estimated_fee'] as num?)?.toInt() ?? 0,
    minOrder: (j['min_order_amount'] as num?)?.toInt() ?? 0,
    mapPoint: MapPoint.fromJson(j['map_point']),
  );

  Map<String, dynamic> toJson() => {
    'id': id,
    'name': name,
    'distance_m': distanceM,
    'rating_avg': rating,
    'rating_count': ratingCount,
    'is_open': isOpen,
    'estimated_fee': fee,
    'min_order_amount': minOrder,
    'map_point': mapPoint?.toJson(),
  };

  final String id;
  final String name;
  final int distanceM;
  final double? rating;
  final int ratingCount;
  final bool isOpen;
  final int fee;
  final int minOrder;
  final MapPoint? mapPoint;
}

class ProductCard {
  const ProductCard({
    required this.id,
    required this.name,
    required this.price,
    required this.unit,
    required this.storeName,
    required this.distanceM,
    this.stockHint,
    this.storeId,
    this.storeOpen = false,
    this.storeMapPoint,
  });

  factory ProductCard.fromJson(Map<String, dynamic> j) => ProductCard(
    id: j['id'] as String,
    name: j['name'] as String,
    price: (j['price'] as num).toInt(),
    unit: j['unit'] as String,
    storeName: (j['store'] as Map<String, dynamic>)['name'] as String,
    distanceM: (j['distance_m'] as num).toInt(),
    stockHint: j['stock_hint'] as String?,
    storeId: (j['store'] as Map<String, dynamic>)['id'] as String?,
    storeOpen: (j['store'] as Map<String, dynamic>)['is_open'] == true,
    storeMapPoint: MapPoint.fromJson(
      (j['store'] as Map<String, dynamic>)['map_point'],
    ),
  );

  final String id;
  final String name;
  final int price;
  final String unit;
  final String storeName;
  final int distanceM;
  final String? stockHint;
  final String? storeId;
  final bool storeOpen;
  final MapPoint? storeMapPoint;
}

/// Pin toko pada peta pencarian: dari kartu toko, ditambah toko pemilik produk hasil pencarian.
class StorePinData {
  const StorePinData({
    required this.id,
    required this.name,
    required this.open,
    required this.point,
    this.card,
  });
  final String id;
  final String name;
  final bool open;
  final MapPoint point;
  final StoreCard? card;
}

List<StorePinData> pinsFor(List<StoreCard> stores, List<ProductCard> products) {
  final out = <StorePinData>[];
  final seen = <String>{};
  for (final s in stores) {
    final p = s.mapPoint;
    if (p == null || !seen.add(s.id)) continue;
    out.add(
      StorePinData(id: s.id, name: s.name, open: s.isOpen, point: p, card: s),
    );
  }
  for (final pr in products) {
    final id = pr.storeId;
    final p = pr.storeMapPoint;
    if (id == null || p == null || !seen.add(id)) continue;
    out.add(
      StorePinData(id: id, name: pr.storeName, open: pr.storeOpen, point: p),
    );
  }
  return out;
}

class ProductDetail {
  const ProductDetail({
    required this.id,
    required this.name,
    required this.description,
    required this.price,
    required this.unit,
    required this.isAvailable,
    required this.stockHint,
    required this.storeName,
    this.minQty = 1,
    this.storeOpen = true,
  });

  factory ProductDetail.fromJson(Map<String, dynamic> j) => ProductDetail(
    id: j['id'] as String,
    name: j['name'] as String,
    description: j['description'] as String?,
    price: (j['price'] as num).toInt(),
    unit: j['unit'] as String,
    isAvailable: j['is_available'] == true,
    stockHint: j['stock_hint'] as String?,
    storeName: (j['store'] as Map<String, dynamic>)['name'] as String,
    minQty: (j['min_qty'] as num?)?.toDouble() ?? 1,
    storeOpen: (j['store'] as Map<String, dynamic>)['is_open'] != false,
  );

  final String id;
  final String name;
  final String? description;
  final int price;
  final String unit;
  final double minQty;
  final bool isAvailable;
  final String? stockHint;
  final String storeName;
  final bool storeOpen;
}

class Review {
  const Review(this.rating, this.comment);
  factory Review.fromJson(Map<String, dynamic> j) =>
      Review((j['rating'] as num).toInt(), j['comment'] as String?);
  final int rating;
  final String? comment;
}

class StoreDetail {
  const StoreDetail({
    required this.card,
    required this.description,
    required this.radiusM,
  });
  factory StoreDetail.fromJson(Map<String, dynamic> j) => StoreDetail(
    card: StoreCard.fromJson(j),
    description: j['description'] as String?,
    radiusM: (j['delivery_radius_m'] as num).toInt(),
  );
  final StoreCard card;
  final String? description;
  final int radiusM;
}

/// Filter pencarian (BUY-DISC-03).
class DiscoveryFilter {
  const DiscoveryFilter({
    this.categoryId,
    this.minPrice,
    this.maxPrice,
    this.openOnly = false,
    this.productSort = 'distance',
  });
  final String? categoryId;

  /// distance, price_asc, price_desc, newest (hanya untuk produk).
  final String productSort;
  final int? minPrice;
  final int? maxPrice;
  final bool openOnly;

  Map<String, dynamic> toQuery() => {
    'category_id': ?categoryId,
    'min_price': ?minPrice,
    'max_price': ?maxPrice,
    if (openOnly) 'open_only': true,
  };
}

/// Validasi filter harga: min <= max, tidak negatif.
String? validatePriceRange(String min, String max) {
  final a = min.trim().isEmpty ? null : int.tryParse(min.trim());
  final b = max.trim().isEmpty ? null : int.tryParse(max.trim());
  if ((min.trim().isNotEmpty && a == null) ||
      (max.trim().isNotEmpty && b == null) ||
      (a != null && a < 0) ||
      (b != null && b < 0)) {
    return 'Harga harus bilangan bulat tidak negatif.';
  }
  if (a != null && b != null && a > b) {
    return 'Harga minimum tidak boleh lebih besar dari maksimum.';
  }
  return null;
}
