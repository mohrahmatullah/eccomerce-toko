import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../domain/auth_models.dart';
import 'auth_providers.dart';
import 'widgets/auth_widgets.dart';

class SessionsPage extends ConsumerStatefulWidget {
  const SessionsPage({super.key});

  @override
  ConsumerState<SessionsPage> createState() => _SessionsPageState();
}

class _SessionsPageState extends ConsumerState<SessionsPage> {
  List<SessionItem> _sessions = const [];
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final list = await ref.read(authRepositoryProvider).listSessions();
      if (mounted) setState(() => _sessions = list);
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _revoke(SessionItem s) async {
    setState(() => _error = null);
    try {
      await ref.read(authRepositoryProvider).revokeSession(s.id);
      await _load();
    } catch (e) {
      if (mounted) setState(() => _error = errorMessage(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final others = _sessions.where((s) => !s.current).toList();
    return Scaffold(
      appBar: AppBar(
        title: const Text('Sesi aktif'),
        leading: IconButton(
          icon: const Icon(Icons.arrow_back),
          tooltip: 'Kembali',
          onPressed: () => context.go('/'),
        ),
      ),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            AuthErrorText(_error),
            if (_loading) const Center(child: CircularProgressIndicator()),
            Semantics(
              identifier: 'session_list',
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final s in _sessions)
                    _SessionCard(session: s, onRevoke: () => _revoke(s)),
                  if (!_loading && _error == null && others.isEmpty)
                    const Padding(
                      padding: EdgeInsets.symmetric(vertical: 12),
                      child: Text(
                        'Tidak ada sesi lain.',
                        style: TextStyle(color: AppTokens.mutedForeground),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SessionCard extends StatelessWidget {
  const _SessionCard({required this.session, required this.onRevoke});

  final SessionItem session;
  final VoidCallback onRevoke;

  @override
  Widget build(BuildContext context) {
    final last = session.lastSeenAt.toLocal();
    String two(int v) => v.toString().padLeft(2, '0');
    return Card(
      elevation: 2,
      margin: const EdgeInsets.only(bottom: 12),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    '${session.platform} · ${session.appPkg}',
                    style: const TextStyle(fontWeight: FontWeight.w600),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    'Terakhir aktif ${two(last.day)}/${two(last.month)}/${last.year} ${two(last.hour)}.${two(last.minute)}',
                    style: const TextStyle(color: AppTokens.mutedForeground),
                  ),
                ],
              ),
            ),
            if (session.current)
              const DdkStatusPill.ok('Sesi ini')
            else
              Semantics(
                identifier: 'session_revoke_button',
                child: OutlinedButton(
                  onPressed: onRevoke,
                  style: OutlinedButton.styleFrom(
                    minimumSize: const Size(
                      AppTokens.touchMin,
                      AppTokens.touchMin,
                    ),
                    foregroundColor: AppTokens.danger,
                  ),
                  child: const Text('Cabut'),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
