import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_logo.dart';
import '../../auth/presentation/widgets/auth_widgets.dart';

const sellerWebUrl = String.fromEnvironment(
  'SELLER_WEB_URL',
  defaultValue: 'https://daridanke.id/',
);

/// Layar sambutan penjual untuk yang belum masuk: hero hijau, tiga keunggulan, dua CTA.
class LandingPage extends StatelessWidget {
  const LandingPage({super.key});

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, c) => SingleChildScrollView(
            padding: const EdgeInsets.all(16),
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: c.maxHeight - 32),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  DecoratedBox(
                    decoration: BoxDecoration(
                      color: AppTokens.primary,
                      borderRadius: BorderRadius.circular(20),
                    ),
                    child: Padding(
                      padding: const EdgeInsets.all(20),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Row(
                            children: [
                              const DdkLogoMark(
                                size: 28,
                                color: AppTokens.onPrimary,
                                detail: AppTokens.primary,
                              ),
                              const SizedBox(width: 8),
                              Flexible(
                                child: Text(
                                  'DariDanKe $authRoleLabel',
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: text.titleMedium?.copyWith(
                                    color: AppTokens.onPrimary,
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: 24),
                          Semantics(
                            identifier: 'landing_hero',
                            header: true,
                            child: Text(
                              'Jual dari rumah ke tetangga sekitar',
                              style: text.headlineMedium?.copyWith(
                                color: AppTokens.onPrimary,
                                fontWeight: FontWeight.w700,
                                height: 1.15,
                              ),
                            ),
                          ),
                          const SizedBox(height: 10),
                          Text(
                            'Terima pesanan di sekitar toko Anda, antar sendiri, '
                            'bayar di tempat (COD). Tanpa potongan uang pembeli.',
                            style: text.bodyMedium?.copyWith(
                              color: AppTokens.onPrimary.withValues(alpha: 0.9),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 20),
                  const _Benefit(
                    icon: Icons.place_outlined,
                    title: 'Pembeli di sekitar',
                    caption: 'Dalam radius yang Anda tentukan sendiri.',
                  ),
                  const _Benefit(
                    icon: Icons.payments_outlined,
                    title: 'Tunai saat barang sampai',
                    caption: 'Tanpa menunggu pencairan.',
                  ),
                  const _Benefit(
                    icon: Icons.verified_user_outlined,
                    title: 'Dilindungi PIN serah-terima',
                    caption: 'Klaim fiktif sulit terjadi.',
                  ),
                  const SizedBox(height: 12),
                  Semantics(
                    identifier: 'landing_cta_register',
                    child: FilledButton(
                      style: FilledButton.styleFrom(
                        backgroundColor: AppTokens.accent,
                        foregroundColor: AppTokens.onAccent,
                        minimumSize: const Size.fromHeight(52),
                      ),
                      onPressed: () => context.go('/register'),
                      child: const Text('Daftar jadi penjual'),
                    ),
                  ),
                  const SizedBox(height: 10),
                  Semantics(
                    identifier: 'landing_cta_login',
                    child: OutlinedButton(
                      style: OutlinedButton.styleFrom(
                        minimumSize: const Size.fromHeight(52),
                      ),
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
          ),
        ),
      ),
    );
  }
}

class _Benefit extends StatelessWidget {
  const _Benefit({
    required this.icon,
    required this.title,
    required this.caption,
  });

  final IconData icon;
  final String title;
  final String caption;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        children: [
          Container(
            width: 44,
            height: 44,
            decoration: BoxDecoration(
              color: AppTokens.primarySoft,
              borderRadius: BorderRadius.circular(12),
            ),
            child: Icon(icon, color: AppTokens.primary),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
                ),
                Text(
                  caption,
                  style: text.bodySmall?.copyWith(
                    color: AppTokens.mutedForeground,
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
