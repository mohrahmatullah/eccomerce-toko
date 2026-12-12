import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';

/// Pin toko. Status tidak hanya lewat warna: buka = pin penuh + "Buka", tutup = pin kosong + "Tutup".
class StorePin extends StatelessWidget {
  const StorePin({
    super.key,
    required this.id,
    required this.name,
    required this.open,
    this.selected = false,
    this.onTap,
  });

  final String id;
  final String name;
  final bool open;
  final bool selected;
  final VoidCallback? onTap;

  /// Ukuran kotak penanda; ujung pin tepat di tengah kotak (= koordinat).
  static const double width = 132;
  static const double height = 76;

  @override
  Widget build(BuildContext context) {
    final label = '$name · ${open ? 'Buka' : 'Tutup'}';
    return Semantics(
      identifier: 'map_store_pin_$id',
      button: true,
      label: label,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: SizedBox(
          width: width,
          height: height,
          child: Stack(
            alignment: Alignment.topCenter,
            children: [
              Positioned(
                top: 0,
                child: Icon(
                  open ? Icons.location_on : Icons.location_on_outlined,
                  size: selected ? 44 : 38,
                  color: AppTokens.primary,
                ),
              ),
              Positioned(
                top: 40,
                left: 0,
                right: 0,
                child: ExcludeSemantics(
                  child: Text(
                    label,
                    maxLines: 2,
                    textAlign: TextAlign.center,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: selected ? FontWeight.w700 : FontWeight.w600,
                      color: AppTokens.foreground,
                      shadows: const [
                        Shadow(color: Colors.white, blurRadius: 3),
                        Shadow(color: Colors.white, blurRadius: 3),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
