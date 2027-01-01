import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:openstream/data/openstream_repository.dart';
import 'package:openstream/features/openstream_app.dart';
import 'package:openstream/src/rust/api.dart' as api;

class FakeRepository implements OpenStreamRepository {
  final List<api.DownloadDto> downloadItems = [];
  api.SettingsDto current = const api.SettingsDto(
    theme: 'dark',
    accent: 'brand',
    searchLimit: 100,
  );

  @override
  Future<api.SettingsDto> settings() async => current;
  @override
  Future<void> saveSettings(api.SettingsDto settings) async {
    current = settings;
  }

  @override
  Future<List<api.ExtensionDto>> extensions() async => const [
    api.ExtensionDto(
      id: 'fixture',
      name: 'Fixture',
      version: '1.0.0',
      enabled: true,
      selected: true,
    ),
  ];
  @override
  Future<api.AppUpdateDto?> checkAppUpdate() async => null;
  @override
  Future<void> setExtension(
    api.ExtensionDto extension, {
    required bool enabled,
    required bool selected,
  }) async {}
  @override
  Future<api.FlowDto> beginFlow(api.SearchItemDto item) async =>
      const api.FlowDto(kind: 'cancelled', options: []);
  @override
  Future<api.FlowDto> continueFlow(int token, String choice) async =>
      const api.FlowDto(kind: 'cancelled', options: []);
  @override
  Future<void> cancelFlow(int token) async {}
  @override
  Future<BigInt> startDownload(String url, String title) async {
    final id = BigInt.from(downloadItems.length + 1);
    downloadItems.add(
      api.DownloadDto(
        id: id,
        title: title,
        state: 'downloading',
        bytes: BigInt.zero,
      ),
    );
    return id;
  }

  @override
  Future<List<api.DownloadDto>> downloads() async => List.of(downloadItems);
  @override
  Future<bool> cancelDownload(BigInt id) async {
    final index = downloadItems.indexWhere((item) => item.id == id);
    if (index < 0) return false;
    final item = downloadItems[index];
    downloadItems[index] = api.DownloadDto(
      id: id,
      title: item.title,
      state: 'cancelled',
      bytes: item.bytes,
    );
    return true;
  }

  @override
  Future<api.SearchResponseDto> search(String query, int? year) async =>
      const api.SearchResponseDto(results: [], coverage: [], truncated: false);
}

class EmptyRepository extends FakeRepository {
  @override
  Future<List<api.ExtensionDto>> extensions() async => [];
}

class ManagedRepository extends FakeRepository {
  bool enabled = true;
  bool selected = true;

  @override
  Future<List<api.ExtensionDto>> extensions() async => [
    api.ExtensionDto(
      id: 'fixture',
      name: 'Fixture',
      version: '1.0.0',
      enabled: enabled,
      selected: selected,
    ),
  ];

  @override
  Future<void> setExtension(
    api.ExtensionDto extension, {
    required bool enabled,
    required bool selected,
  }) async {
    this.enabled = enabled;
    this.selected = selected;
  }
}

class UpdateRepository extends FakeRepository {
  @override
  Future<api.AppUpdateDto?> checkAppUpdate() async => const api.AppUpdateDto(
    version: '0.2.0',
    notes: 'New features',
    page: 'https://example.invalid/release',
  );
}

class ChoiceRepository extends FakeRepository {
  @override
  Future<api.SearchResponseDto> search(String query, int? year) async =>
      const api.SearchResponseDto(
        results: [
          api.SearchItemDto(
            title: 'Example',
            url: 'https://example.invalid/item',
            source: 'fixture',
          ),
        ],
        coverage: [],
        truncated: false,
      );

  @override
  Future<api.FlowDto> beginFlow(api.SearchItemDto item) async =>
      const api.FlowDto(
        kind: 'choice',
        title: 'Release',
        token: 1,
        options: [api.ChoiceDto(id: '0', label: '1080p')],
      );

  @override
  Future<api.FlowDto> continueFlow(int token, String choice) async =>
      const api.FlowDto(
        kind: 'ready',
        options: [],
        media: api.MediaDto(
          url: 'https://example.invalid/media',
          title: 'Example',
          kind: 'media',
          headersRequired: false,
        ),
      );
}

void main() {
  testWidgets('search overlay clears input and closes on cancel', (
    tester,
  ) async {
    await tester.pumpWidget(OpenStreamApp(repository: FakeRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Clear search'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Clear search'), findsNothing);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.text('Search OpenStream'), findsNothing);
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    expect(find.byType(EditableText), findsOneWidget);
  });
  testWidgets('extensions can be deselected, disabled and enabled', (
    tester,
  ) async {
    final repository = ManagedRepository();
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Fixture'));
    await tester.pumpAndSettle();
    expect(repository.selected, isFalse);
    expect(find.text('1.0.0 · Not selected'), findsOneWidget);
    await tester.tap(find.byTooltip('Manage Fixture'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Disable'));
    await tester.pumpAndSettle();
    expect(repository.enabled, isFalse);
    expect(find.text('1.0.0 · Disabled'), findsOneWidget);
    await tester.tap(find.byTooltip('Manage Fixture'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Enable'));
    await tester.pumpAndSettle();
    expect(repository.enabled, isTrue);
    expect(repository.selected, isTrue);
  });

  testWidgets('app update asks for confirmation', (tester) async {
    await tester.pumpWidget(OpenStreamApp(repository: UpdateRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Update app'));
    await tester.pumpAndSettle();
    expect(find.text('Update OpenStream?'), findsOneWidget);
    await tester.tap(find.text('Not now'));
    await tester.pumpAndSettle();
    expect(find.text('Update OpenStream?'), findsNothing);
  });

  testWidgets('search requires a selected extension', (tester) async {
    await tester.pumpWidget(OpenStreamApp(repository: EmptyRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.tap(find.text('Search').last);
    await tester.pump();
    expect(find.text('Select at least one extension'), findsOneWidget);
    expect(find.text('Search OpenStream'), findsOneWidget);
  });

  testWidgets('search opens and displays empty results', (tester) async {
    await tester.pumpWidget(OpenStreamApp(repository: FakeRepository()));
    await tester.pumpAndSettle();
    expect(find.text('Tap here to search'), findsOneWidget);
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.tap(find.text('Search').last);
    await tester.pumpAndSettle();
    expect(find.text('No results found'), findsOneWidget);
  });

  testWidgets('appearance changes are saved', (tester) async {
    final repository = FakeRepository();
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Settings'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Light'));
    await tester.pumpAndSettle();
    expect(repository.current.theme, 'light');
    await tester.ensureVisible(find.text('50'));
    await tester.tap(find.text('50'));
    await tester.pumpAndSettle();
    expect(repository.current.searchLimit, 50);
  });

  testWidgets('mobile layout opens extension drawer', (tester) async {
    tester.view.physicalSize = const Size(390, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    await tester.pumpWidget(OpenStreamApp(repository: EmptyRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.menu));
    await tester.pumpAndSettle();
    expect(find.text('Extensions'), findsOneWidget);
    expect(find.text('No extensions installed yet.'), findsOneWidget);
  });
  testWidgets('resolve choices continue to external handoff', (tester) async {
    await tester.pumpWidget(OpenStreamApp(repository: ChoiceRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.tap(find.text('Search').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(ListTile, 'Example'));
    await tester.pumpAndSettle();
    expect(find.text('Release'), findsOneWidget);
    await tester.tap(find.text('1080p'));
    await tester.pumpAndSettle();
    expect(find.text('Open externally'), findsOneWidget);
  });

  testWidgets('direct downloads can be started and cancelled', (tester) async {
    final repository = ChoiceRepository();
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText), 'Example');
    await tester.tap(find.text('Search').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(ListTile, 'Example'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('1080p'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Download'));
    await tester.pumpAndSettle();
    expect(repository.downloadItems.single.state, 'downloading');
    await tester.tap(find.byTooltip('Downloads'));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Cancel download'));
    await tester.pumpAndSettle();
    expect(repository.downloadItems.single.state, 'cancelled');
  });
}
