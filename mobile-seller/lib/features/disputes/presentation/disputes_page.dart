import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../orders/domain/order_models.dart' show rupiah;
import '../data/disputes_api.dart';
import '../domain/dispute_models.dart';

class DisputesPage extends ConsumerStatefulWidget {
  const DisputesPage({super.key});

  @override
  ConsumerState<DisputesPage> createState() => _DisputesPageState();
}

class _DisputesPageState extends ConsumerState<DisputesPage> {
  List<Dispute>? _rows;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final r = await ref.read(disputesApiProvider).list();
      if (mounted) setState(() => _rows = r);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rows = _rows;
    return Scaffold(
      appBar: AppBar(title: const Text('Sengketa')),
      body: _error != null && rows == null
          ? DdkErrorState(message: _error!, onRetry: _load)
          : rows == null
          ? const DdkLoadingList()
          : rows.isEmpty
          ? Semantics(
              identifier: 'seller_dispute_empty',
              container: true,
              child: const DdkEmptyState(
                icon: Icons.gavel_outlined,
                title: 'Belum ada sengketa',
                message:
                    'Komplain pembeli atas pesanan Anda akan tampil di sini.',
              ),
            )
          : DdkViewport(
              child: ListView.builder(
                padding: const EdgeInsets.all(16),
                itemCount: rows.length,
                itemBuilder: (context, i) {
                  final d = rows[i];
                  final t = Theme.of(context).textTheme;
                  return Semantics(
                    identifier: 'seller_dispute_item_${d.id}',
                    child: Card(
                      clipBehavior: Clip.antiAlias,
                      child: InkWell(
                        onTap: () => context.push('/disputes/${d.id}'),
                        child: Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                d.orderCode,
                                style: t.titleMedium?.copyWith(
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                              const SizedBox(height: 4),
                              Text(
                                '${reasonLabels[d.reason] ?? d.reason} · ${rupiah(d.requestedAmount)}',
                                style: t.bodySmall?.copyWith(
                                  color: AppTokens.mutedForeground,
                                ),
                              ),
                              const SizedBox(height: 8),
                              DdkStatusPill(statusLabel(d.status)),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
            ),
    );
  }
}
