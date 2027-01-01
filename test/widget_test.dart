import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:openstream/data/openstream_repository.dart';
import 'package:openstream/features/openstream_app.dart';
import 'package:openstream/src/rust/api.dart' as api;

class FakeRepository implements OpenStreamRepository {
  @override
  Future<api.SettingsDto> settings() async =>
      const api.SettingsDto(theme: 'dark', accent: 'brand', searchLimit: 100);
  @override
  Future<void> saveSettings(api.SettingsDto settings) async {}
  @override
  Future<List<api.ExtensionDto>> extensions() async => [];
  @override
  Future<void> setExtension(
    api.ExtensionDto extension, {
    required bool enabled,
    required bool selected,
  }) async {}
  @override
  Future<api.MediaDto?> resolve(api.SearchItemDto item) async => null;
  @override
  Future<api.SearchResponseDto> search(String query, int? year) async =>
      const api.SearchResponseDto(results: [], coverage: [], truncated: false);
}

void main() {
  testWidgets('search opens and displays empty results', (tester) async {
    await tester.pumpWidget(OpenStreamApp(repository: FakeRepository()));
    await tester.pumpAndSettle();
    expect(find.text('Tap here to search'), findsOneWidget);
    await tester.tap(find.text('Start a search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.tap(find.text('Search').last);
    await tester.pumpAndSettle();
    expect(find.text('No results found'), findsOneWidget);
  });
}
