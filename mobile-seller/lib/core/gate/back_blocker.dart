import 'package:material_ui/material_ui.dart';

/// Menelan tombol kembali Android selama layar pemblokir (force-update, persetujuan) tampil.
/// Layar ini dipasang di `MaterialApp.builder`, di luar Navigator/Router, sehingga `PopScope` tidak
/// punya route untuk menahan kembali dan aktivitas tertutup. Observer ini dipanggil setelah Router
/// (yang sudah dilepas saat gate aktif), jadi tidak mengganggu navigasi normal.
class BackBlocker extends StatefulWidget {
  const BackBlocker({super.key, required this.child});
  final Widget child;

  @override
  State<BackBlocker> createState() => _BackBlockerState();
}

class _BackBlockerState extends State<BackBlocker> with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Future<bool> didPopRoute() async => true;

  @override
  Widget build(BuildContext context) => widget.child;
}
