import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';

/// API discovery palsu yang selalu kosong; untuk tes yang hanya melewati beranda.
class EmptyDiscoveryApi implements DiscoveryApi {
  @override
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async => const [];
  @override
  Future<List<ProductCard>> products(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async => const [];
  @override
  Future<StoreDetail> store(Spot s, String id) async =>
      throw UnimplementedError();
  @override
  Future<List<ProductCard>> storeProducts(Spot s, String id) async => const [];
  @override
  Future<ProductDetail> product(Spot s, String id) async =>
      throw UnimplementedError();
  @override
  Future<List<Review>> reviews(String storeId) async => const [];
  @override
  Future<List<CategoryOption>> categories() async => const [];
}
