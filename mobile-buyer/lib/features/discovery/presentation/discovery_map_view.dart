import 'package:flutter_map/flutter_map.dart';
import 'package:latlong2/latlong.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/map/ddk_map.dart';
import '../../../core/map/store_pin.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../domain/discovery_models.dart';
import 'discovery_widgets.dart';

/// Mode peta Beranda: titik pembeli, lingkaran radius, pin toko, dan kartu toko untuk pin terpilih.
/// Pin berasal dari hasil discovery yang sama dengan daftar (radius, filter, kata kunci).
class DiscoveryMapView extends StatefulWidget {
  const DiscoveryMapView({
    super.key,
    required this.me,
    required this.radiusM,
    required this.pins,
    required this.onOpenStore,
    required this.onShowList,
    this.height = 340,
  });

  final LatLng me;
  final int radiusM;
  final List<StorePinData> pins;
  final void Function(String storeId) onOpenStore;
  final VoidCallback onShowList;
  final double height;

  @override
  State<DiscoveryMapView> createState() => _DiscoveryMapViewState();
}

class _DiscoveryMapViewState extends State<DiscoveryMapView> {
  String? _selected;

  StorePinData? get _sel {
    for (final p in widget.pins) {
      if (p.id == _selected) return p;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final sel = _sel;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SizedBox(
          height: widget.height,
          child: DdkMap(
            key: ValueKey(
              '${widget.radiusM}-${widget.me.latitude.toStringAsFixed(3)}-${widget.me.longitude.toStringAsFixed(3)}',
            ),
            semanticsId: 'discovery_map',
            label: 'Peta toko di sekitar Anda',
            center: widget.me,
            radiusM: widget.radiusM.toDouble(),
            onShowList: widget.onShowList,
            markers: [
              for (final p in widget.pins)
                Marker(
                  point: LatLng(p.point.lat, p.point.lng),
                  width: StorePin.width,
                  height: StorePin.height,
                  child: StorePin(
                    id: p.id,
                    name: p.name,
                    open: p.open,
                    selected: p.id == _selected,
                    onTap: () => setState(() => _selected = p.id),
                  ),
                ),
            ],
          ),
        ),
        if (widget.pins.isEmpty)
          Semantics(
            identifier: 'map_empty',
            container: true,
            child: const Padding(
              padding: EdgeInsets.symmetric(vertical: 8),
              child: DdkNotice(
                'Belum ada toko di radius ini',
                icon: Icons.storefront_outlined,
              ),
            ),
          ),
        if (sel != null)
          Semantics(
            identifier: 'map_store_sheet',
            container: true,
            child: sel.card != null
                ? StoreCardTile(
                    store: sel.card!,
                    onTap: () => widget.onOpenStore(sel.id),
                  )
                : Card(
                    child: ListTile(
                      title: Text(sel.name),
                      subtitle: Text(sel.open ? 'Buka' : 'Tutup'),
                      onTap: () => widget.onOpenStore(sel.id),
                    ),
                  ),
          ),
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Text(
            'Lokasi toko perkiraan (±100 m). Alamat lengkap tampil setelah pesanan diterima.',
            style: Theme.of(context).textTheme.bodySmall
                ?.copyWith(color: AppTokens.mutedForeground),
          ),
        ),
      ],
    );
  }
}
