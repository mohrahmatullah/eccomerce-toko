import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:buyer/app.dart';

void main() {
  testWidgets('aplikasi menampilkan shell dengan id Semantics yang stabil', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(const ProviderScope(child: App()));
    await tester.pumpAndSettle();
    expect(find.text('DariDanKe Pembeli'), findsOneWidget);
    expect(find.bySemanticsIdentifier('app_shell_buyer'), findsOneWidget);
    handle.dispose();
  });
}
