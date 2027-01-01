import 'package:material_ui/material_ui.dart';

/// A decorative arrow pointing toward the search button.
class CurlyArrow extends StatelessWidget {
  const CurlyArrow({super.key, required this.color});

  final Color color;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: IgnorePointer(
      child: CustomPaint(
        size: const Size(76, 64),
        painter: _ArrowPainter(color),
      ),
    ),
  );
}

class _ArrowPainter extends CustomPainter {
  const _ArrowPainter(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    canvas.scale(size.width / 76, size.height / 64);
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final line = Path()
      ..moveTo(3, 5)
      ..cubicTo(28, 1, 42, 9, 37, 22)
      ..cubicTo(33, 33, 22, 29, 26, 19)
      ..cubicTo(33, 7, 58, 28, 71, 57);
    canvas.drawPath(line, paint);
    canvas.drawPath(
      Path()
        ..moveTo(60, 53)
        ..lineTo(71, 57)
        ..lineTo(72, 45),
      paint,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_ArrowPainter oldDelegate) => color != oldDelegate.color;
}
