import 'dart:convert';

import '../../../core/storage/secure_storage.dart';
import '../domain/discovery_models.dart';

const discoveryCacheKey = 'ddk_discovery_stores';

/// Daftar toko terakhir yang berhasil dimuat (NFR-09): dipakai saat offline bersama banner offline.
/// Hanya kartu toko (tanpa PII); data akurat selalu dihitung ulang server saat online.
class DiscoveryCache {
  const DiscoveryCache(this._store);
  final SecureStore _store;

  Future<void> save(List<StoreCard> stores) => _store.write(
    discoveryCacheKey,
    jsonEncode([for (final s in stores) s.toJson()]),
  );

  Future<List<StoreCard>> load() async {
    final raw = await _store.read(discoveryCacheKey);
    if (raw == null) return const [];
    try {
      return [
        for (final j in jsonDecode(raw) as List)
          StoreCard.fromJson(j as Map<String, dynamic>),
      ];
    } on Object {
      return const []; // cache rusak dibuang diam-diam; server tetap sumber kebenaran
    }
  }
}
