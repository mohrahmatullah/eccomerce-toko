import 'package:material_ui/material_ui.dart';

/// Placeholder awal. Diganti `buyer_home`/`seller_home` setelah fitur auth (8m).
class ShellPage extends StatelessWidget {
  const ShellPage({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(
        child: Semantics(
          identifier: 'app_shell_seller',
          child: const Text('DariDanKe Penjual'),
        ),
      ),
    );
  }
}
