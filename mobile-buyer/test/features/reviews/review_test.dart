import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/orders/domain/order_models.dart';
import 'package:buyer/features/reviews/data/reviews_api.dart';
import 'package:buyer/features/reviews/presentation/review_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/orders_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeReviewsApi implements ReviewsApi {
  final sent = <({String order, int rating, String? comment})>[];
  ApiException? error;

  @override
  Future<void> submit(
    String orderId, {
    required int rating,
    String? comment,
  }) async {
    if (error != null) throw error!;
    sent.add((order: orderId, rating: rating, comment: comment));
  }
}

Future<void> pump(WidgetTester t, FakeReviewsApi api) async {
  t.view.physicalSize = const Size(800, 3200);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    ProviderScope(
      overrides: [reviewsApiProvider.overrideWithValue(api)],
      child: MaterialApp.router(
        routerConfig: GoRouter(
          routes: [
            GoRoute(
              path: '/',
              builder: (_, _) => const Scaffold(body: Text('detail pesanan')),
              routes: [
                GoRoute(
                  path: 'review',
                  builder: (_, _) => const ReviewPage(orderId: 'o1'),
                ),
              ],
            ),
          ],
          initialLocation: '/review',
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('C03 4 bintang + komentar terkirim lalu kembali', (t) async {
    final api = FakeReviewsApi();
    await pump(t, api);
    await t.tap(byId('review_rating_star_4'));
    await t.enterText(find.byType(TextField), 'Segar dan cepat');
    await t.tap(byId('review_submit'));
    await t.pumpAndSettle();
    expect(api.sent.single.rating, 4);
    expect(api.sent.single.comment, 'Segar dan cepat');
    expect(api.sent.single.order, 'o1');
    expect(find.text('Ulasan terkirim'), findsOneWidget);
    expect(find.text('detail pesanan'), findsOneWidget);
  });

  testWidgets('tombol kirim nonaktif sebelum memilih bintang', (t) async {
    final api = FakeReviewsApi();
    await pump(t, api);
    final button = find.descendant(
      of: byId('review_submit'),
      matching: find.byType(FilledButton),
    );
    expect(t.widget<FilledButton>(button).enabled, isFalse);
    await t.tap(byId('review_rating_star_1'));
    await t.pump();
    expect(t.widget<FilledButton>(button).enabled, isTrue);
    expect(api.sent, isEmpty);
  });

  testWidgets('N03 ulasan kedua: pesan server tampil, tetap di layar', (
    t,
  ) async {
    final api = FakeReviewsApi()
      ..error = const ApiException(
        status: 409,
        code: 'ALREADY_EXISTS',
        message: 'Data sudah ada.',
      );
    await pump(t, api);
    await t.tap(byId('review_rating_star_5'));
    await t.pump();
    await t.tap(byId('review_submit'));
    await t.pumpAndSettle();
    expect(byId('review_error'), findsOneWidget);
    expect(find.text('Data sudah ada.'), findsOneWidget);
    expect(byId('review_submit'), findsOneWidget);
  });

  test('tombol ulasan di detail pesanan: hanya selesai dan belum diulas', () {
    OrderDetail d(String s, {bool reviewed = false}) => OrderDetail(
      summary: summary(s),
      timeline: const [],
      items: const [],
      cancelImpact: 'NONE',
      sellerPhone: null,
      reviewed: reviewed,
    );
    expect(d('COMPLETED').canReview, isTrue);
    expect(d('DELIVERED_PAID').canReview, isTrue);
    expect(d('COMPLETED', reviewed: true).canReview, isFalse);
    expect(d('PREPARING').canReview, isFalse);
  });
}
