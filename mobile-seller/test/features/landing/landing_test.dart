import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/landing/presentation/landing_page.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

void main() {
  testWidgets('landing menampilkan hero dan CTA', (t) async {
    await t.pumpWidget(const MaterialApp(home: LandingPage()));
    expect(byId('landing_hero'), findsOneWidget);
    expect(byId('landing_cta_register'), findsOneWidget);
    expect(byId('landing_cta_login'), findsOneWidget);
    expect(byId('landing_web_link'), findsOneWidget);
  });
}
