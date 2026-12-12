import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';

/// Lebar konten maksimum agar tidak melebar di tablet/jendela besar (skill flutter-build-responsive-layout).
const double ddkMaxContentWidth = 640;

/// Memusatkan konten dengan lebar maksimum; keputusan dari ruang tersedia, bukan jenis perangkat.
class DdkPage extends StatelessWidget {
  const DdkPage({super.key, required this.child, this.maxWidth});

  final Widget child;
  final double? maxWidth;

  @override
  Widget build(BuildContext context) {
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth ?? ddkMaxContentWidth),
        child: child,
      ),
    );
  }
}

/// Dipasang sekali di `MaterialApp.builder`: seluruh layar dan dialog dibatasi lebar 640 di jendela besar,
/// area di luarnya berlatar sama dengan layar (bukan hitam).
class DdkViewport extends StatelessWidget {
  const DdkViewport({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: Theme.of(context).scaffoldBackgroundColor,
      child: DdkPage(child: child),
    );
  }
}

class DdkSectionHeader extends StatelessWidget {
  const DdkSectionHeader(this.title, {super.key, this.action});

  final String title;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 4),
      child: Row(
        children: [
          Expanded(
            child: Text(
              title,
              style: Theme.of(context).textTheme.titleMedium
                  ?.copyWith(fontWeight: FontWeight.w600),
            ),
          ),
          ?action,
        ],
      ),
    );
  }
}

/// Kartu angka ringkas. Angka memakai tabular figures agar tidak bergeser.
class DdkStatCard extends StatelessWidget {
  const DdkStatCard({
    super.key,
    required this.id,
    required this.label,
    required this.value,
  });

  final String id;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: id,
      container: true,
      label: '$label: $value',
      child: ExcludeSemantics(
        child: Card(
          margin: EdgeInsets.zero,
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  label,
                  style: t.bodySmall?.copyWith(
                    color: AppTokens.mutedForeground,
                  ),
                ),
                const SizedBox(height: 4),
                FittedBox(
                  fit: BoxFit.scaleDown,
                  alignment: Alignment.centerLeft,
                  child: Text(
                    value,
                    style: t.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                      fontFeatures: const [FontFeature.tabularFigures()],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Pintasan berikon: kartu dengan ikon, label, subjudul; sasaran sentuh >= 48.
class DdkActionTile extends StatelessWidget {
  const DdkActionTile({
    super.key,
    required this.id,
    required this.icon,
    required this.label,
    required this.onTap,
    this.subtitle,
    this.badge,
  });

  final String id;
  final IconData icon;
  final String label;
  final String? subtitle;
  final String? badge;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: id,
      button: true,
      label: badge == null ? label : '$label, $badge',
      child: ExcludeSemantics(
        child: Card(
          margin: EdgeInsets.zero,
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: onTap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Row(
                      children: [
                        Container(
                          width: 40,
                          height: 40,
                          decoration: BoxDecoration(
                            color: AppTokens.primarySoft,
                            borderRadius: BorderRadius.circular(12),
                          ),
                          child: Icon(icon, color: AppTokens.primary),
                        ),
                        const Spacer(),
                        if (badge != null) DdkStatusPill.warning(badge!),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: t.titleSmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    if (subtitle != null)
                      Text(
                        subtitle!,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: t.bodySmall?.copyWith(
                          color: AppTokens.mutedForeground,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

enum DdkTone { ok, warning, danger, neutral }

/// Status = titik + teks (tidak pernah warna saja).
class DdkStatusPill extends StatelessWidget {
  const DdkStatusPill(
    this.label, {
    super.key,
    this.tone = DdkTone.neutral,
    this.showDot = true,
  });
  const DdkStatusPill.ok(this.label, {super.key})
    : tone = DdkTone.ok,
      showDot = true;
  const DdkStatusPill.warning(this.label, {super.key})
    : tone = DdkTone.warning,
      showDot = true;
  const DdkStatusPill.danger(this.label, {super.key})
    : tone = DdkTone.danger,
      showDot = true;

  final String label;
  final DdkTone tone;
  final bool showDot;

  @override
  Widget build(BuildContext context) {
    final (fg, bg) = switch (tone) {
      DdkTone.ok => (AppTokens.primary, AppTokens.primarySoft),
      DdkTone.warning => (AppTokens.warning, AppTokens.warningSoft),
      DdkTone.danger => (AppTokens.danger, AppTokens.dangerSoft),
      DdkTone.neutral => (AppTokens.mutedForeground, AppTokens.border),
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(99),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (showDot) ...[
            Container(
              width: 7,
              height: 7,
              decoration: BoxDecoration(color: fg, shape: BoxShape.circle),
            ),
            const SizedBox(width: 6),
          ],
          Flexible(
            child: Text(
              label,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                color: fg,
                fontSize: 12,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Nada status pesanan: titik + teks selalu, warna hanya penguat.
DdkTone toneForOrderStatus(String status) {
  if (status.startsWith('PENDING')) return DdkTone.warning;
  if (status == 'COMPLETED') return DdkTone.ok;
  if (status.startsWith('CANCELLED') ||
      status == 'REJECTED' ||
      status == 'EXPIRED' ||
      status.contains('FAILED')) {
    return DdkTone.danger;
  }
  return DdkTone.neutral;
}

/// Baris pesanan: kode (satu baris), status berpil, subjudul dan total.
class DdkOrderTile extends StatelessWidget {
  const DdkOrderTile({
    super.key,
    required this.id,
    required this.code,
    required this.statusText,
    required this.status,
    required this.subtitle,
    required this.total,
    required this.onTap,
  });

  final String id;
  final String code;
  final String status;
  final String statusText;
  final String subtitle;
  final String total;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Semantics(
      identifier: id,
      child: Card(
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        code,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.titleSmall?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Total(total: total),
                  ],
                ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 4,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    DdkStatusPill(statusText, tone: toneForOrderStatus(status)),
                    Text(
                      subtitle,
                      style: t.bodySmall?.copyWith(
                        color: AppTokens.mutedForeground,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class Total extends StatelessWidget {
  const Total({super.key, required this.total});
  final String total;

  @override
  Widget build(BuildContext context) => Text(
    total,
    style: Theme.of(context).textTheme.titleSmall?.copyWith(
      fontWeight: FontWeight.w700,
      fontFeatures: const [FontFeature.tabularFigures()],
    ),
  );
}

class DdkEmptyState extends StatelessWidget {
  const DdkEmptyState({
    super.key,
    required this.icon,
    required this.title,
    this.message,
    this.action,
  });

  final IconData icon;
  final String title;
  final String? message;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 48, color: AppTokens.mutedForeground),
            const SizedBox(height: 12),
            Text(
              title,
              textAlign: TextAlign.center,
              style: t.titleMedium?.copyWith(fontWeight: FontWeight.w600),
            ),
            if (message != null) ...[
              const SizedBox(height: 4),
              Text(
                message!,
                textAlign: TextAlign.center,
                style: t.bodyMedium?.copyWith(color: AppTokens.mutedForeground),
              ),
            ],
            if (action != null) ...[const SizedBox(height: 16), action!],
          ],
        ),
      ),
    );
  }
}

/// Keadaan galat dengan tombol coba lagi (pesan dari server apa adanya).
class DdkErrorState extends StatelessWidget {
  const DdkErrorState({super.key, required this.message, this.onRetry});

  final String message;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Icon(
              Icons.error_outline,
              size: 40,
              color: AppTokens.danger,
            ),
            const SizedBox(height: 12),
            Text(
              message,
              textAlign: TextAlign.center,
              style: t.bodyLarge,
            ),
            if (onRetry != null) ...[
              const SizedBox(height: 16),
              OutlinedButton(onPressed: onRetry, child: const Text('Coba lagi')),
            ],
          ],
        ),
      ),
    );
  }
}

/// Kerangka memuat: blok abu berbentuk kartu agar tata letak tidak melompat.
class DdkLoadingList extends StatelessWidget {
  const DdkLoadingList({super.key, this.count = 4, this.height = 84});

  final int count;
  final double height;

  @override
  Widget build(BuildContext context) => Semantics(
    label: 'Memuat',
    child: ListView.builder(
      physics: const NeverScrollableScrollPhysics(),
      padding: const EdgeInsets.all(16),
      itemCount: count,
      itemBuilder: (_, _) => Container(
        height: height,
        margin: const EdgeInsets.only(bottom: 12),
        decoration: BoxDecoration(
          color: AppTokens.border.withValues(alpha: 0.6),
          borderRadius: BorderRadius.circular(12),
        ),
      ),
    ),
  );
}

/// Pita informasi: ikon + teks, untuk peringatan ringan (mis. toko tutup).
class DdkNotice extends StatelessWidget {
  const DdkNotice(
    this.message, {
    super.key,
    this.icon = Icons.info_outline,
    this.tone = DdkTone.warning,
  });

  final String message;
  final IconData icon;
  final DdkTone tone;

  @override
  Widget build(BuildContext context) {
    final (fg, bg) = switch (tone) {
      DdkTone.ok => (AppTokens.primary, AppTokens.primarySoft),
      DdkTone.warning => (AppTokens.warning, AppTokens.warningSoft),
      DdkTone.danger => (AppTokens.danger, AppTokens.dangerSoft),
      DdkTone.neutral => (AppTokens.mutedForeground, AppTokens.border),
    };
    return DecoratedBox(
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(icon, size: 20, color: fg),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                message,
                style: Theme.of(
                  context,
                ).textTheme.bodyMedium?.copyWith(color: AppTokens.foreground),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
