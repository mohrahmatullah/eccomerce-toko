import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/config/env.dart';
import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/theme_controller.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../../auth/presentation/auth_providers.dart';
import '../data/profile_api.dart';

/// Validasi nama sama dengan server (2-60 karakter, tanpa karakter kontrol).
String? validateName(String raw) {
  final n = raw.trim();
  if (n.runes.any((c) => c < 0x20 || (c >= 0x7f && c < 0xa0))) {
    return 'Nama tidak boleh memuat karakter kontrol.';
  }
  if (n.length < 2 || n.length > 60) return 'Nama harus 2-60 karakter.';
  return null;
}

const _themeLabels = {
  ThemeMode.light: 'Terang',
  ThemeMode.dark: 'Gelap',
  ThemeMode.system: 'Sistem',
};

class ProfilePage extends ConsumerStatefulWidget {
  const ProfilePage({super.key});

  @override
  ConsumerState<ProfilePage> createState() => _ProfilePageState();
}

class _ProfilePageState extends ConsumerState<ProfilePage> {
  final _name = TextEditingController();
  Profile? _profile;
  String? _error;
  String? _nameError;
  String? _notice;
  var _loading = true;
  var _busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final p = await ref.read(profileApiProvider).get();
      if (!mounted) return;
      setState(() {
        _profile = p;
        _name.text = p.fullName;
        _loading = false;
      });
    } on ApiException catch (e) {
      if (mounted) {
        setState(() {
          _error = e.message;
          _loading = false;
        });
      }
    }
  }

  Future<void> _run(Future<void> Function() f, {String? done}) async {
    setState(() {
      _busy = true;
      _error = null;
      _notice = null;
    });
    try {
      await f();
      if (mounted && done != null) setState(() => _notice = done);
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
    if (mounted) setState(() => _busy = false);
  }

  Future<void> _save() async {
    final problem = validateName(_name.text);
    setState(() => _nameError = problem);
    if (problem != null) return;
    await _run(() async {
      await ref.read(profileApiProvider).saveName(_name.text.trim());
      await _load();
    }, done: 'Profil tersimpan');
  }

  Future<void> _toggleWa(bool v) => _run(() async {
    await ref.read(profileApiProvider).setWaNotify(v);
    final p = _profile!;
    setState(
      () =>
          _profile = Profile(fullName: p.fullName, phone: p.phone, waNotify: v),
    );
  });

  @override
  Widget build(BuildContext context) {
    final offline = isOffline(ref);
    final enabled = !offline && !_busy;
    final mode = ref.watch(themeModeProvider);
    final p = _profile;
    return Scaffold(
      appBar: AppBar(title: const Text('Profil')),
      body: _loading
          ? const DdkLoadingList(count: 3, height: 110)
          : DdkViewport(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (_error != null)
                    Semantics(
                      identifier: 'profile_error',
                      container: true,
                      child: Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: DdkNotice(
                          _error!,
                          icon: Icons.error_outline,
                          tone: DdkTone.danger,
                        ),
                      ),
                    ),
                  if (_notice != null)
                    Semantics(
                      identifier: 'profile_notice',
                      container: true,
                      child: Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: DdkNotice(
                          _notice!,
                          icon: Icons.check_circle_outline,
                          tone: DdkTone.ok,
                        ),
                      ),
                    ),
                  if (p != null) ...[
                    const DdkSectionHeader('Akun'),
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Semantics(
                              identifier: 'profile_name_input',
                              child: TextField(
                                controller: _name,
                                maxLength: 60,
                                decoration: InputDecoration(
                                  labelText: 'Nama lengkap',
                                  errorText: _nameError,
                                ),
                              ),
                            ),
                            Semantics(
                              identifier: 'profile_save',
                              child: FilledButton(
                                style: FilledButton.styleFrom(
                                  minimumSize: const Size.fromHeight(48),
                                ),
                                onPressed: enabled ? _save : null,
                                child: const Text('Simpan'),
                              ),
                            ),
                            if (offline)
                              const Padding(
                                padding: EdgeInsets.only(top: 12),
                                child: DdkNotice(
                                  'Perubahan memerlukan koneksi internet.',
                                  icon: Icons.wifi_off_outlined,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ],
                  const DdkSectionHeader('Preferensi'),
                  Card(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (p != null)
                          Semantics(
                            identifier: 'profile_notif_wa_toggle',
                            toggled: p.waNotify,
                            child: SwitchListTile(
                              title: const Text('Notifikasi WhatsApp'),
                              value: p.waNotify,
                              onChanged: enabled ? _toggleWa : null,
                            ),
                          ),
                        Padding(
                          padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                'Tema',
                                style: Theme.of(context).textTheme.titleSmall
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                              const SizedBox(height: 8),
                              Wrap(
                                spacing: 8,
                                runSpacing: 8,
                                children: [
                                  for (final m in ThemeMode.values)
                                    Semantics(
                                      identifier: 'profile_theme_${m.name}',
                                      selected: mode == m,
                                      child: ChoiceChip(
                                        label: Text(_themeLabels[m]!),
                                        selected: mode == m,
                                        onSelected: (_) => ref
                                            .read(themeModeProvider.notifier)
                                            .set(m),
                                      ),
                                    ),
                                ],
                              ),
                              const SizedBox(height: 8),
                              Semantics(
                                identifier: 'profile_theme_current',
                                child: Text(
                                  'Tema aktif: ${_themeLabels[mode]}',
                                  style: Theme.of(context).textTheme.bodySmall
                                      ?.copyWith(
                                        color: AppTokens.mutedForeground,
                                      ),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  const DdkSectionHeader('Bantuan dan data'),
                  Semantics(
                    identifier: 'profile_help',
                    child: OutlinedButton(
                      onPressed: () => context.push('/help'),
                      child: const Text('Pusat bantuan'),
                    ),
                  ),
                  const SizedBox(height: 8),
                  Semantics(
                    identifier: 'profile_export_request',
                    child: OutlinedButton(
                      onPressed: enabled
                          ? () => _run(
                              ref.read(profileApiProvider).requestExport,
                              done: 'Permintaan diterima. Anda akan diberi tahu saat data siap.',
                            )
                          : null,
                      child: const Text('Minta salinan data saya'),
                    ),
                  ),
                  const SizedBox(height: 16),
                  Semantics(
                    identifier: 'profile_version',
                    child: Text(
                      'Versi aplikasi ${Env.appVersion}',
                      style: Theme.of(context).textTheme.bodySmall
                          ?.copyWith(color: AppTokens.mutedForeground),
                    ),
                  ),
                  const SizedBox(height: 16),
                  Semantics(
                    identifier: 'auth_logout_button',
                    button: true,
                    child: OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        foregroundColor: AppTokens.danger,
                      ),
                      onPressed: () =>
                          ref.read(authControllerProvider.notifier).signOut(),
                      icon: const Icon(Icons.logout),
                      label: const Text('Keluar'),
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
