import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:openstream/data/openstream_repository.dart';
import 'package:openstream/features/openstream_app.dart';
import 'package:openstream/src/rust/api.dart' as api;

api.ExtensionDto extensionDto({
  String id = 'fixture',
  String name = 'Fixture',
  String version = '1.0.0',
  String kind = 'recipe',
  bool enabled = true,
  bool selected = true,
  List<String> missingRequires = const [],
  String? updateAvailable,
  String? monogram,
  bool hasPrevious = false,
}) => api.ExtensionDto(
  id: id,
  name: name,
  description: 'Fixture extension',
  version: version,
  monogram: monogram,
  kind: kind,
  enabled: enabled,
  selected: selected,
  missingRequires: missingRequires,
  updateAvailable: updateAvailable,
  hasPrevious: hasPrevious,
  status: missingRequires.isEmpty ? 'idle' : 'missing_requires',
);

api.ExtensionActionResultDto actionOk(api.ExtensionDto extension) =>
    api.ExtensionActionResultDto(ok: true, extension_: extension);

api.ExtensionActionResultDto actionError(String code, [String? message]) =>
    api.ExtensionActionResultDto(
      ok: false,
      errorCode: code,
      errorMessage: message ?? code,
    );

class FakeRepository implements OpenStreamRepository {
  final List<api.DownloadDto> downloadItems = [];
  List<api.ExtensionDto> extensionItems = [extensionDto()];
  List<api.UpdateInfoDto> availableUpdates = [];
  final Set<String> updateFailures = {};
  final List<String> addedUrls = [];
  api.ExtensionActionResultDto? addResult;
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
  Future<List<api.ExtensionDto>> extensions() async => List.of(extensionItems);
  @override
  Future<api.AppUpdateDto?> checkAppUpdate() async => null;
  @override
  Future<api.ExtensionActionResultDto> addExtension(String url) async {
    addedUrls.add(url);
    final result =
        addResult ??
        actionOk(
          extensionDto(
            id: 'added',
            name: 'Added',
            monogram: 'AD',
            version: '1.0.0',
          ),
        );
    if (result.ok && result.extension_ != null) {
      extensionItems.add(result.extension_!);
    }
    return result;
  }

  @override
  Future<api.ExtensionActionResultDto> removeExtension(String id) async {
    extensionItems.removeWhere((item) => item.id == id);
    return const api.ExtensionActionResultDto(ok: true);
  }

  @override
  Future<api.ExtensionActionResultDto> setExtensionEnabled(
    String id, {
    required bool enabled,
  }) async {
    final index = extensionItems.indexWhere((item) => item.id == id);
    if (index < 0) return actionError('not_found');
    final old = extensionItems[index];
    final updated = extensionDto(
      id: old.id,
      name: old.name,
      version: old.version,
      kind: old.kind,
      monogram: old.monogram,
      enabled: enabled,
      selected: enabled,
      missingRequires: old.missingRequires,
      updateAvailable: old.updateAvailable,
      hasPrevious: old.hasPrevious,
    );
    extensionItems[index] = updated;
    return actionOk(updated);
  }

  @override
  Future<api.ExtensionActionResultDto> setExtensionSelected(
    String id, {
    required bool selected,
  }) async {
    final index = extensionItems.indexWhere((item) => item.id == id);
    if (index < 0) return actionError('not_found');
    final old = extensionItems[index];
    if (selected && old.missingRequires.isNotEmpty) {
      return actionError('missing_requires');
    }
    final updated = extensionDto(
      id: old.id,
      name: old.name,
      version: old.version,
      kind: old.kind,
      monogram: old.monogram,
      enabled: old.enabled,
      selected: selected,
      missingRequires: old.missingRequires,
      updateAvailable: old.updateAvailable,
      hasPrevious: old.hasPrevious,
    );
    extensionItems[index] = updated;
    return actionOk(updated);
  }

  @override
  Future<api.ExtensionActionResultDto> rollbackExtension(String id) async {
    return const api.ExtensionActionResultDto(ok: true);
  }

  @override
  Future<List<api.UpdateInfoDto>> checkExtensionUpdates() async =>
      List.of(availableUpdates);

  @override
  Future<List<api.ExtensionUpdateResultDto>> updateExtensions(
    List<String> ids,
  ) async {
    final results = <api.ExtensionUpdateResultDto>[];
    for (final id in ids) {
      if (updateFailures.contains(id)) {
        results.add(
          api.ExtensionUpdateResultDto(
            id: id,
            ok: false,
            errorCode: 'unreachable',
            errorMessage: 'Could not reach the extension URL',
          ),
        );
        continue;
      }
      final index = extensionItems.indexWhere((item) => item.id == id);
      if (index < 0) {
        results.add(
          api.ExtensionUpdateResultDto(
            id: id,
            ok: false,
            errorCode: 'not_found',
            errorMessage: 'Extension not found',
          ),
        );
        continue;
      }
      final old = extensionItems[index];
      final nextVersion =
          availableUpdates
              .where((update) => update.id == id)
              .map((update) => update.newVersion)
              .firstOrNull ??
          old.version;
      final updated = extensionDto(
        id: old.id,
        name: old.name,
        version: nextVersion,
        kind: old.kind,
        monogram: old.monogram,
        enabled: old.enabled,
        selected: old.selected,
        missingRequires: old.missingRequires,
        hasPrevious: true,
      );
      extensionItems[index] = updated;
      results.add(
        api.ExtensionUpdateResultDto(id: id, ok: true, extension_: updated),
      );
    }
    return results;
  }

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
  EmptyRepository() {
    extensionItems = [];
  }
}

class ManagedRepository extends FakeRepository {
  ManagedRepository() {
    extensionItems = [extensionDto()];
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

Finder addExtensionField() => find.byWidgetPredicate(
  (widget) =>
      widget is TextField &&
      widget.decoration?.hintText == 'Add extension by URL',
);

void main() {
  testWidgets('search overlay clears input and closes on cancel', (
    tester,
  ) async {
    await tester.pumpWidget(OpenStreamApp(repository: FakeRepository()));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText).last, 'Example');
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Clear search'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Clear search'), findsNothing);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.text('Search OpenStream'), findsNothing);
    await tester.tap(find.text('Tap here to search'));
    await tester.pumpAndSettle();
    expect(find.byType(EditableText), findsNWidgets(2));
  });
  testWidgets('extensions can be deselected, disabled and enabled', (
    tester,
  ) async {
    final repository = ManagedRepository();
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Fixture'));
    await tester.pumpAndSettle();
    expect(repository.extensionItems.single.selected, isFalse);
    expect(find.text('1.0.0 · Not selected'), findsOneWidget);
    await tester.tap(find.byTooltip('Manage Fixture'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Disable'));
    await tester.pumpAndSettle();
    expect(repository.extensionItems.single.enabled, isFalse);
    expect(find.text('1.0.0 · Disabled'), findsOneWidget);
    await tester.tap(find.byTooltip('Manage Fixture'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Enable'));
    await tester.pumpAndSettle();
    expect(repository.extensionItems.single.enabled, isTrue);
    expect(repository.extensionItems.single.selected, isTrue);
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
    await tester.enterText(find.byType(EditableText).last, 'Example');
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
    await tester.enterText(find.byType(EditableText).last, 'Example');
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
    await tester.enterText(find.byType(EditableText).last, 'Example');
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
    await tester.enterText(find.byType(EditableText).last, 'Example');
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

  testWidgets('add extension validates URL and shows inline errors', (
    tester,
  ) async {
    final repository = FakeRepository();
    repository.addResult = actionError('unreachable');
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.enterText(
      addExtensionField(),
      'http://example.invalid/recipe.json',
    );
    await tester.tap(find.byTooltip('Add extension'));
    await tester.pumpAndSettle();
    expect(find.text('URL must start with https://'), findsOneWidget);
    expect(repository.addedUrls, isEmpty);

    await tester.enterText(
      addExtensionField(),
      'https://example.invalid/recipe.json',
    );
    await tester.tap(find.byTooltip('Add extension'));
    await tester.pumpAndSettle();
    expect(find.text('Could not reach the extension URL'), findsOneWidget);

    repository.addResult = null;
    await tester.tap(find.byTooltip('Add extension'));
    await tester.pumpAndSettle();
    expect(find.text('Added Added'), findsOneWidget);
  });

  testWidgets('extension updates are checked and applied', (tester) async {
    final repository = FakeRepository();
    repository.extensionItems = [extensionDto(updateAvailable: '1.1.0')];
    repository.availableUpdates = const [
      api.UpdateInfoDto(
        id: 'fixture',
        currentVersion: '1.0.0',
        newVersion: '1.1.0',
      ),
    ];
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Check for extension updates'));
    await tester.pumpAndSettle();
    expect(find.text('Update extensions?'), findsOneWidget);
    await tester.tap(find.text('Update').last);
    await tester.pumpAndSettle();
    expect(repository.extensionItems.single.version, '1.1.0');
    expect(find.textContaining('Updated extension to 1.1.0'), findsOneWidget);
  });

  testWidgets('built-in extensions show updates with app and no remove', (
    tester,
  ) async {
    final repository = FakeRepository();
    repository.extensionItems = [
      extensionDto(
        id: 'builtin',
        name: 'Built-in',
        kind: 'builtin',
        updateAvailable: '2.0.0',
      ),
    ];
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Manage Built-in'));
    await tester.pumpAndSettle();
    expect(find.text('Updates with app'), findsOneWidget);
    expect(find.text('Remove'), findsNothing);
  });

  testWidgets('remove recipe requires confirmation', (tester) async {
    final repository = FakeRepository();
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Manage Fixture'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();
    expect(find.text('Remove Fixture?'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(repository.extensionItems, hasLength(1));
    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove').last);
    await tester.pumpAndSettle();
    expect(repository.extensionItems, isEmpty);
    expect(find.text('No extensions installed yet.'), findsOneWidget);
  });

  testWidgets('missing requires cannot be selected', (tester) async {
    final repository = FakeRepository();
    repository.extensionItems = [
      extensionDto(missingRequires: const ['dep'], selected: false),
    ];
    await tester.pumpWidget(OpenStreamApp(repository: repository));
    await tester.pumpAndSettle();
    expect(find.textContaining('Missing: dep'), findsOneWidget);
    await tester.tap(find.text('Fixture'));
    await tester.pumpAndSettle();
    expect(
      find.textContaining('Missing required extensions: dep'),
      findsOneWidget,
    );
    expect(repository.extensionItems.single.selected, isFalse);
  });
}
