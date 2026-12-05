import 'dart:convert';

import 'package:seller/core/theme/app_theme.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

// MASTER.md: Inter saja, bobot 400-700; dibundel agar tidak bergantung pada font sistem.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('tema memakai Inter', () {
    expect(buildAppTheme().textTheme.bodyMedium?.fontFamily, 'Inter');
  });

  test('Inter dibundel dengan bobot 400, 500, 600, 700', () async {
    final manifest =
        jsonDecode(await rootBundle.loadString('FontManifest.json'))
            as List<dynamic>;
    final inter = manifest.cast<Map<String, dynamic>>().firstWhere(
      (f) => f['family'] == 'Inter',
    );
    final weights = (inter['fonts'] as List<dynamic>)
        .map((f) => (f as Map<String, dynamic>)['weight'])
        .toSet();
    expect(weights, {400, 500, 600, 700});
    for (final f in inter['fonts'] as List<dynamic>) {
      final data = await rootBundle.load((f as Map)['asset'] as String);
      expect(data.lengthInBytes, greaterThan(100000));
    }
  });
}
