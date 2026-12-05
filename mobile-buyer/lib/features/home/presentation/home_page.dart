import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../auth/presentation/auth_providers.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';

/// Placeholder beranda pembeli. Isi (discovery) milik change discovery-radius.
class HomePage extends ConsumerWidget {
  const HomePage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final user = ref.watch(authControllerProvider).user;
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const SizedBox(height: 24),
              Semantics(
                identifier: 'home_buyer',
                child: Text(
                  'Halo, ${user?.fullName ?? ''}',
                  style: Theme.of(context).textTheme.headlineSmall,
                ),
              ),
              const Spacer(),
              AuthLinkButton(
                id: 'auth_logout_button',
                label: 'Keluar',
                onPressed: () =>
                    ref.read(authControllerProvider.notifier).signOut(),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
