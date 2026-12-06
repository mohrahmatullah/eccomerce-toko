import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../auth/presentation/widgets/auth_widgets.dart';

const sellerWebUrl = String.fromEnvironment(
  'SELLER_WEB_URL',
  defaultValue: 'https://daridanke.id/',
);

/// Layar sambutan penjual untuk yang belum masuk.
class LandingPage extends StatelessWidget {
  const LandingPage({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(24),
          children: [
            Semantics(
              identifier: 'landing_hero',
              child: Text(
                'Jual dari rumah ke tetangga sekitar',
                style: Theme.of(context).textTheme.headlineMedium,
              ),
            ),
            const SizedBox(height: 12),
            const Text(
              'Terima pesanan di sekitar toko Anda, antar sendiri, bayar di '
              'tempat (COD). Tanpa potongan uang pembeli.',
            ),
            const SizedBox(height: 24),
            Semantics(
              identifier: 'landing_cta_register',
              child: FilledButton(
                onPressed: () => context.go('/login'),
                child: const Text('Daftar jadi penjual'),
              ),
            ),
            const SizedBox(height: 8),
            Semantics(
              identifier: 'landing_cta_login',
              child: OutlinedButton(
                onPressed: () => context.go('/login'),
                child: const Text('Masuk'),
              ),
            ),
            AuthLinkButton(
              id: 'landing_web_link',
              label: 'Gunakan versi web',
              onPressed: () => launchUrl(
                Uri.parse(sellerWebUrl),
                mode: LaunchMode.externalApplication,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
