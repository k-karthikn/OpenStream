import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:openstream/features/openstream_app.dart';

import 'widget_test.dart' show ChoiceRepository;

void main() {
  testWidgets('search remains usable at 200% text size on a phone', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(360, 800);
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await tester.pumpWidget(OpenStreamApp(repository: ChoiceRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText).last, 'Example');
    await tester.pumpAndSettle();
    expect(find.byTooltip('Clear search'), findsOneWidget);
  });

  for (final width in [360.0, 390.0, 719.0, 720.0, 820.0, 1280.0, 1440.0]) {
    testWidgets('search and navigation fit at width $width', (tester) async {
      tester.view.physicalSize = Size(width, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      await tester.pumpWidget(OpenStreamApp(repository: ChoiceRepository()));
      await tester.pumpAndSettle();
      if (width < 720) {
        await tester.tap(find.byIcon(Icons.menu));
        await tester.pumpAndSettle();
        expect(find.text('Extensions'), findsOneWidget);
        await tester.binding.handlePopRoute();
        await tester.pumpAndSettle();
      } else {
        expect(find.text('Extensions'), findsOneWidget);
      }
      await tester.tap(find.text('Tap here to search'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(EditableText).last, 'Example');
      await tester.tap(find.text('Search').last);
      await tester.pumpAndSettle();
      expect(find.widgetWithText(ListTile, 'Example'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  }
}
