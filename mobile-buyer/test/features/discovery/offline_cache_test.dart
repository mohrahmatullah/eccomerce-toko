import 'dart:convert';

import 'package:buyer/app.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/network/connectivity.dart';
import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:buyer/features/discovery/data/discovery_cache.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';
import '../../support/gate_fakes.dart';
import '../../support/location_fakes.dart';
import 'discovery_test.dart' show FakeDiscoveryApi;

Finder byId(String id) => find.bySemanticsIdentifier(id);

class _OfflineApi extends FakeDiscoveryApi {
  @override
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async => throw const ApiException(
    status: 0,
    code: 'NETWORK_ERROR',
    message: networkErrorMessage,
  );
}

// hardening-release-C11 (NFR-09): offline -> banner + daftar toko terakhir, tanpa galat, aksi mutasi nonaktif.
void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('offline: banner, daftar cache terakhir, keranjang nonaktif', (
    t,
  ) async {
    final store = MemStore()
      ..m[discoveryCacheKey] = jsonEncode([
        {
          'id': 'c1',
          'name': 'Toko Cache',
          'distance_m': 700,
          'rating_avg': 4.2,
          'rating_count': 2,
          'is_open': true,
          'estimated_fee': 0,
          'min_order_amount': 0,
        },
      ]);
    await t.pumpWidget(
      ProviderScope(
        overrides: [
          gateApiProvider.overrideWithValue(FakeGateApi()),
          locationServiceProvider.overrideWithValue(FakeLocationService()),
          authRepositoryProvider.overrideWithValue(
            FakeAuthRepository()..restored = buyerSession,
          ),
          secureStoreProvider.overrideWithValue(store),
          discoveryApiProvider.overrideWithValue(_OfflineApi()),
          pushLifecycleProvider.overrideWith((ref) {}),
          onlineProvider.overrideWith((ref) => Stream.value(false)),
        ],
        child: const App(),
      ),
    );
    await t.pumpAndSettle();
    expect(byId('offline_banner'), findsOneWidget);
    expect(byId('discovery_list'), findsOneWidget);
    expect(find.text('Toko Cache'), findsOneWidget);
    expect(byId('disc_error'), findsNothing);
    final cart = t.widget<NavigationDestination>(
      find.ancestor(
        of: byId('home_cart_button'),
        matching: find.byType(NavigationDestination),
      ),
    );
    expect(cart.enabled, isFalse); // NFR-09 + mobile-ui-polish-E02
  });

  test('cache rusak dibuang dan tidak melempar', () async {
    final store = MemStore()..m[discoveryCacheKey] = '{bukan-json';
    expect(await DiscoveryCache(store).load(), isEmpty);
  });
}
