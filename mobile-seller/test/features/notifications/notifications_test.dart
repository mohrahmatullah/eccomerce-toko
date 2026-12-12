import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/providers.dart';
import 'package:seller/features/notifications/data/notifications_api.dart';
import 'package:seller/features/notifications/domain/notification_models.dart';
import 'package:seller/features/notifications/presentation/notifications_page.dart';

import '../../support/auth_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeNotifs implements NotificationsApi {
  final read = <String>{};
  @override
  Future<List<NotificationRow>> list() async => [
    NotificationRow(
      id: '1',
      title: 'Pesanan baru',
      template: 'order_baru_penjual',
      createdAt: DateTime.utc(2026, 12, 5),
      read: read.contains('1'),
    ),
  ];
  @override
  Future<void> markRead(String id) async => read.add(id);
}

Future<void> pump(WidgetTester t, FakeNotifs api, MemStore store) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(800, 3200);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        notificationsApiProvider.overrideWithValue(api),
        secureStoreProvider.overrideWithValue(store),
      ],
      child: const MaterialApp(home: NotificationsPage()),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('tandai dibaca', (t) async {
    final api = FakeNotifs();
    await pump(t, api, MemStore());
    expect(byId('notif_item_0'), findsOneWidget);
    await t.tap(byId('notif_mark_0'));
    await t.pumpAndSettle();
    expect(api.read, {'1'});
    expect(byId('notif_read_0'), findsOneWidget);
  });

  testWidgets('nada tersimpan dan dimuat ulang', (t) async {
    final store = MemStore();
    await pump(t, FakeNotifs(), store);
    await t.tap(byId('notif_sound_bell'));
    await t.pumpAndSettle();
    expect(store.m[soundKey], 'bell');
    await pump(t, FakeNotifs(), store);
    final chip = t.widget<ChoiceChip>(
      find.descendant(
        of: byId('notif_sound_bell'),
        matching: find.byType(ChoiceChip),
      ),
    );
    expect(chip.selected, isTrue);
    expect(find.text('Nada aktif: Lonceng'), findsOneWidget);
  });
}
