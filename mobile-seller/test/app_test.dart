import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/app.dart';

void main() {
  testWidgets('aplikasi menampilkan shell dengan id Semantics yang stabil', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(const ProviderScope(child: App()));
    await tester.pumpAndSettle();
    expect(find.text('DariDanKe Penjual'), findsOneWidget);
    expect(find.bySemanticsIdentifier('app_shell_seller'), findsOneWidget);
    handle.dispose();
  });
}
