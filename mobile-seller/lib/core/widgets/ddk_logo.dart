import 'package:material_ui/material_ui.dart';

import '../theme/app_tokens.dart';

/// Logo pin + panah (daridanke-mark.svg) digambar langsung: tanpa aset atau package tambahan.
class DdkLogoMark extends StatelessWidget {
  const DdkLogoMark({
    super.key,
    this.size = 32,
    this.color = AppTokens.primary,
    this.detail = AppTokens.onPrimary,
  });

  final double size;
  final Color color;
  final Color detail;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: CustomPaint(
      size: Size.square(size),
      painter: _MarkPainter(color, detail),
    ),
  );
}

class _MarkPainter extends CustomPainter {
  _MarkPainter(this.color, this.detail);
  final Color color;
  final Color detail;

  @override
  void paint(Canvas canvas, Size size) {
    final s = size.width / 64;
    canvas.scale(s);
    final pin = Path()
      ..moveTo(32, 3)
      ..cubicTo(19.8, 3, 10, 12.6, 10, 24.8)
      ..cubicTo(10, 41, 32, 61, 32, 61)
      ..cubicTo(32, 61, 54, 41, 54, 24.8)
      ..cubicTo(54, 12.6, 44.2, 3, 32, 3)
      ..close();
    canvas.drawPath(pin, Paint()..color = color);
    canvas.drawCircle(const Offset(21, 25), 3.4, Paint()..color = detail);
    final arrow = Path()
      ..moveTo(27.5, 25)
      ..lineTo(42, 25)
      ..moveTo(36, 18.5)
      ..lineTo(42.5, 25)
      ..lineTo(36, 31.5);
    canvas.drawPath(
      arrow,
      Paint()
        ..color = detail
        ..style = PaintingStyle.stroke
        ..strokeWidth = 4.2
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
  }

  @override
  bool shouldRepaint(_MarkPainter old) =>
      old.color != color || old.detail != detail;
}
