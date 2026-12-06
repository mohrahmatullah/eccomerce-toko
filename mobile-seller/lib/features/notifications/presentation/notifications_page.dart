import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../../strikes/domain/strike_models.dart';
import '../data/notifications_api.dart';
import '../domain/notification_models.dart';

/// Daftar notifikasi penjual + pilihan nada (lokal, bertahan setelah restart).
class NotificationsPage extends ConsumerStatefulWidget {
  const NotificationsPage({super.key});

  @override
  ConsumerState<NotificationsPage> createState() => _NotificationsPageState();
}

class _NotificationsPageState extends ConsumerState<NotificationsPage> {
  List<NotificationRow>? _items;
  String? _error;
  var _sound = 'default';

  @override
  void initState() {
    super.initState();
    _load();
    _loadSound();
  }

  Future<void> _loadSound() async {
    final v = await ref.read(secureStoreProvider).read(soundKey);
    if (mounted && v != null && soundChoices.containsKey(v)) {
      setState(() => _sound = v);
    }
  }

  Future<void> _setSound(String v) async {
    setState(() => _sound = v);
    await ref.read(secureStoreProvider).write(soundKey, v);
  }

  Future<void> _load() async {
    try {
      final r = await ref.read(notificationsApiProvider).list();
      if (mounted) setState(() => _items = r);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  Future<void> _mark(NotificationRow n) async {
    try {
      await ref.read(notificationsApiProvider).markRead(n.id);
      await _load();
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final items = _items;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Notifikasi'),
        leading: BackButton(onPressed: () => context.go('/')),
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Semantics(
            identifier: 'notif_sound_picker',
            child: Wrap(
              spacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                const Text('Nada:'),
                for (final e in soundChoices.entries)
                  Semantics(
                    identifier: 'notif_sound_${e.key}',
                    child: ChoiceChip(
                      label: Text(e.value),
                      selected: _sound == e.key,
                      onSelected: (_) => _setSound(e.key),
                    ),
                  ),
              ],
            ),
          ),
          Semantics(
            identifier: 'notif_sound_current',
            child: Text('Nada aktif: ${soundChoices[_sound]}'),
          ),
          if (_error != null) Text(_error!),
          if (items == null && _error == null)
            const Center(child: CircularProgressIndicator())
          else if (items != null && items.isEmpty)
            Semantics(
              identifier: 'notif_empty',
              child: const Text('Belum ada notifikasi'),
            )
          else if (items != null)
            Semantics(
              identifier: 'notif_list',
              child: Column(
                children: [
                  for (var i = 0; i < items.length; i++)
                    Semantics(
                      identifier: 'notif_item_$i',
                      child: ListTile(
                        title: Text(
                          items[i].title,
                          style: TextStyle(
                            fontWeight: items[i].read
                                ? FontWeight.w400
                                : FontWeight.w700,
                          ),
                        ),
                        subtitle: Text(idDate(items[i].createdAt.toLocal())),
                        trailing: items[i].read
                            ? Semantics(
                                identifier: 'notif_read_$i',
                                child: const Text('Dibaca'),
                              )
                            : Semantics(
                                identifier: 'notif_mark_$i',
                                child: TextButton(
                                  onPressed: () => _mark(items[i]),
                                  child: const Text('Tandai dibaca'),
                                ),
                              ),
                      ),
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
