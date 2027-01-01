import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:openstream/core/theme.dart';

double contrast(Color first, Color second) {
  final a = first.computeLuminance();
  final b = second.computeLuminance();
  return a > b ? (a + 0.05) / (b + 0.05) : (b + 0.05) / (a + 0.05);
}

void main() {
  for (final dark in [false, true]) {
    for (final accent in [
      'brand',
      'lime',
      'sky',
      'orange',
      'violet',
      'pink',
      'red',
      'teal',
      'gold',
    ]) {
      test('theme contrast for dark=$dark accent=$accent', () {
        final colors = StreamColors(dark, accent);
        for (final surface in [
          colors.background,
          colors.elevated,
          colors.surface,
        ]) {
          expect(contrast(colors.label, surface), greaterThanOrEqualTo(4.5));
          expect(
            contrast(colors.secondary, surface),
            greaterThanOrEqualTo(4.5),
          );
        }
        expect(contrast(colors.onFill, colors.fill), greaterThanOrEqualTo(4.5));
      });
    }
  }
}
