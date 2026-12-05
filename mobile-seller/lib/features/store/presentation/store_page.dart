import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';
import '../../onboarding/data/store_api.dart';

/// Status toko: menunggu tinjauan, ditolak (alasan), ditangguhkan, atau aktif.
class StorePage extends ConsumerStatefulWidget {
  const StorePage({super.key});

  @override
  ConsumerState<StorePage> createState() => _StorePageState();
}

class _StorePageState extends ConsumerState<StorePage> {
  MyStore? _store;
  String? _error;
  var _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final s = await ref.read(storeApiProvider).myStore();
      if (!mounted) return;
      if (s == null) {
        context.go('/onboarding');
        return;
      }
      setState(() => _store = s);
    } on ApiException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  String _label(String status) => switch (status) {
    'PENDING_REVIEW' => 'Menunggu verifikasi',
    'ACTIVE' => 'Aktif',
    'REJECTED' => 'Ditolak',
    'SUSPENDED' => 'Ditangguhkan',
    _ => status,
  };

  String _statusId(String status) => switch (status) {
    'PENDING_REVIEW' => 'review_status_pending',
    'ACTIVE' => 'review_status_active',
    'REJECTED' => 'review_status_rejected',
    _ => 'review_status_suspended',
  };

  @override
  Widget build(BuildContext context) {
    final s = _store;
    return AuthScaffold(
      title: 'Toko saya',
      children: [
        if (_loading) const Center(child: CircularProgressIndicator()),
        AuthErrorText(_error),
        if (s != null) ...[
          Semantics(
            identifier: 'store_name',
            child: Text(s.name, style: Theme.of(context).textTheme.titleMedium),
          ),
          const SizedBox(height: 8),
          Semantics(
            identifier: _statusId(s.status),
            child: Text('● ${_label(s.status)}'),
          ),
          if (s.statusReason != null)
            Semantics(
              identifier: 'store_reason',
              child: Text('Alasan: ${s.statusReason}'),
            ),
          if (s.status == 'ACTIVE' && s.offline)
            Semantics(
              identifier: 'store_offline',
              child: const Text(
                'Toko terlihat offline. Buka aplikasi agar pesanan masuk.',
              ),
            ),
          if (s.locationPending)
            Semantics(
              identifier: 'store_location_pending',
              child: const Text('Perubahan lokasi menunggu persetujuan.'),
            ),
        ],
        AuthLinkButton(
          id: 'store_back_button',
          label: 'Kembali',
          onPressed: () => context.go('/'),
        ),
      ],
    );
  }
}
