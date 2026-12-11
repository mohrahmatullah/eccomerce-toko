import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../data/profile_api.dart';

const dpoCacheKey = 'ddk_dpo_contact';

const faqs = [
  (
    'Bagaimana cara membayar?',
    'Pembayaran hanya tunai (COD) langsung ke penjual saat pesanan diterima. DariDanKe tidak memegang uang Anda.',
  ),
  (
    'Kapan saya memberikan PIN serah-terima?',
    'Berikan PIN hanya setelah barang diperiksa dan dibayar. Jangan bagikan PIN lewat WhatsApp atau kepada siapa pun.',
  ),
  (
    'Barang bermasalah, apa yang harus dilakukan?',
    'Ajukan komplain dari halaman pesanan dalam batas waktu yang tertera.',
  ),
];

/// Pusat bantuan: FAQ dan kontak DPO. Kontak terakhir yang berhasil dimuat disimpan untuk dipakai saat offline.
class HelpPage extends ConsumerStatefulWidget {
  const HelpPage({super.key});

  @override
  ConsumerState<HelpPage> createState() => _HelpPageState();
}

class _HelpPageState extends ConsumerState<HelpPage> {
  String? _dpo;
  var _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final store = ref.read(secureStoreProvider);
    String? value;
    try {
      value = await ref.read(profileApiProvider).dpoContact();
      await store.write(dpoCacheKey, value);
    } on ApiException {
      value = await store.read(dpoCacheKey);
    }
    if (mounted) {
      setState(() {
        _dpo = value;
        _loading = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Bantuan')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Text(
            'Pertanyaan umum',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          Semantics(
            identifier: 'help_faq_list',
            container: true,
            child: Column(
              children: [
                for (final f in faqs)
                  ExpansionTile(title: Text(f.$1), children: [Text(f.$2)]),
              ],
            ),
          ),
          const SizedBox(height: 16),
          Text(
            'Pelindungan data pribadi',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          if (_loading)
            const CircularProgressIndicator()
          else if (_dpo != null && _dpo!.isNotEmpty)
            Semantics(
              identifier: 'help_dpo_contact',
              child: Text('Hubungi petugas DPO: $_dpo'),
            )
          else
            const Text('Kontak DPO belum tersedia.'),
        ],
      ),
    );
  }
}
