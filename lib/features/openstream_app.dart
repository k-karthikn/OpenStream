import 'dart:async';
import 'dart:ui';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../core/theme.dart';
import '../data/openstream_repository.dart';
import '../src/rust/api.dart' as api;
import 'curly_arrow.dart';
import 'result_filters.dart';

class OpenStreamApp extends StatefulWidget {
  const OpenStreamApp({super.key, required this.repository});
  final OpenStreamRepository repository;

  @override
  State<OpenStreamApp> createState() => _OpenStreamAppState();
}

class _OpenStreamAppState extends State<OpenStreamApp> {
  api.SettingsDto _settings = const api.SettingsDto(
    theme: 'dark',
    accent: 'brand',
    searchLimit: 100,
  );
  List<api.ExtensionDto> _extensions = [];
  api.SearchResponseDto? _results;
  bool _loading = false;
  String? _error;
  String _filter = '';
  String? _sourceFilter;
  int? _yearFilter;
  ResultSort _sort = ResultSort.relevance;
  String _submittedQuery = '';
  int _searchGeneration = 0;
  final _filterController = TextEditingController();
  String? _managed;
  final _addController = TextEditingController();
  String? _addError;
  bool _addingExtension = false;
  final Set<String> _busyExtensions = {};
  bool _checkingExtensions = false;
  final _query = TextEditingController();
  final _navigator = GlobalKey<NavigatorState>();
  final _downloads = ValueNotifier<List<api.DownloadDto>>([]);
  Timer? _downloadTimer;
  bool _refreshingDownloads = false;
  bool _checkingUpdate = false;

  @override
  void initState() {
    super.initState();
    _load();
    _refreshDownloads();
  }

  @override
  void dispose() {
    _query.dispose();
    _filterController.dispose();
    _addController.dispose();
    _downloadTimer?.cancel();
    _downloads.dispose();
    super.dispose();
  }

  Future<void> _refreshDownloads() async {
    if (_refreshingDownloads) return;
    _refreshingDownloads = true;
    try {
      final items = await widget.repository.downloads();
      if (!mounted) return;
      _downloads.value = items;
      final active = items.any((item) => item.state == 'downloading');
      if (active) {
        _downloadTimer ??= Timer.periodic(
          const Duration(seconds: 1),
          (_) => _refreshDownloads(),
        );
      } else {
        _downloadTimer?.cancel();
        _downloadTimer = null;
      }
    } catch (_) {
      // Keep the last known progress until the next refresh.
    } finally {
      _refreshingDownloads = false;
    }
  }

  Future<void> _startDownload(api.MediaDto media) async {
    final context = _navigator.currentContext;
    try {
      await widget.repository.startDownload(media.url, media.title);
      await _refreshDownloads();
      if (context != null && context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: const Text('Download started'),
            action: SnackBarAction(label: 'View', onPressed: _downloadsSheet),
          ),
        );
      }
    } catch (error) {
      if (context != null && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text('Download failed: $error')));
      }
    }
  }

  void _downloadsSheet() {
    showModalBottomSheet<void>(
      context: _navigator.currentContext!,
      showDragHandle: true,
      builder: (_) => SafeArea(
        child: ValueListenableBuilder<List<api.DownloadDto>>(
          valueListenable: _downloads,
          builder: (context, items, _) => items.isEmpty
              ? const Padding(
                  padding: EdgeInsets.all(24),
                  child: Text('No downloads yet'),
                )
              : ListView(
                  shrinkWrap: true,
                  children: [
                    const ListTile(title: Text('Downloads')),
                    for (final item in items.reversed)
                      ListTile(
                        title: Text(item.title),
                        subtitle: Text(
                          '${item.state} · ${(item.bytes.toDouble() / 1048576).toStringAsFixed(1)} MB${item.error == null ? '' : ' · ${item.error}'}',
                        ),
                        trailing: item.state == 'downloading'
                            ? IconButton(
                                tooltip: 'Cancel download',
                                icon: const Icon(Icons.close),
                                onPressed: () async {
                                  await widget.repository.cancelDownload(
                                    item.id,
                                  );
                                  await _refreshDownloads();
                                },
                              )
                            : item.path != null
                            ? IconButton(
                                tooltip: 'Open file',
                                icon: const Icon(Icons.open_in_new),
                                onPressed: () => launchUrl(
                                  Uri.file(item.path!),
                                  mode: LaunchMode.externalApplication,
                                ),
                              )
                            : null,
                      ),
                  ],
                ),
        ),
      ),
    );
  }

  void _coverageDialog() {
    final coverage = _results?.coverage ?? [];
    showDialog<void>(
      context: _navigator.currentContext!,
      builder: (context) => AlertDialog(
        title: const Text('Search sources'),
        content: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final item in coverage)
                ListTile(
                  title: Text(item.source),
                  subtitle: Text(item.message ?? item.status),
                ),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }

  Future<void> _checkAppUpdate() async {
    if (_checkingUpdate) return;
    setState(() => _checkingUpdate = true);
    try {
      final update = await widget.repository.checkAppUpdate();
      final context = _navigator.currentContext;
      if (context == null || !context.mounted) return;
      if (update == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('OpenStream is up to date')),
        );
        return;
      }
      setState(() => _checkingUpdate = false);
      final confirmed = await showDialog<bool>(
        context: context,
        builder: (dialogContext) => AlertDialog(
          title: const Text('Update OpenStream?'),
          content: SingleChildScrollView(
            child: Text('Version ${update.version}\n\n${update.notes}'),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialogContext, false),
              child: const Text('Not now'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(dialogContext, true),
              child: const Text('Update'),
            ),
          ],
        ),
      );
      if (confirmed == true && context.mounted) {
        final opened = await launchUrl(
          Uri.parse(update.page),
          mode: LaunchMode.externalApplication,
        );
        if (!opened && context.mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            const SnackBar(content: Text('Could not open the release page')),
          );
        }
      }
    } catch (error) {
      final context = _navigator.currentContext;
      if (context != null && context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text('Update check failed: $error')));
      }
    } finally {
      if (mounted) setState(() => _checkingUpdate = false);
    }
  }

  Future<void> _load() async {
    try {
      final settings = await widget.repository.settings();
      final extensions = await widget.repository.extensions();
      if (!mounted) return;
      setState(() {
        _settings = settings;
        _extensions = extensions;
        _error = null;
      });
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _search() async {
    final query = _query.text.trim();
    if (query.isEmpty) return;
    if (!_extensions.any((item) => item.enabled && item.selected)) {
      final context = _navigator.currentContext!;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Select at least one extension')),
      );
      return;
    }
    _navigator.currentState!.pop();
    await _runSearch(query);
  }

  Future<void> _runSearch(String query) async {
    final generation = ++_searchGeneration;
    setState(() {
      _loading = true;
      _error = null;
      _submittedQuery = query;
    });
    try {
      final result = await widget.repository.search(query, null);
      if (mounted && generation == _searchGeneration) {
        setState(() {
          _results = result;
          _filter = '';
          _filterController.clear();
          _sourceFilter = null;
          _yearFilter = null;
          _sort = ResultSort.relevance;
        });
      }
    } catch (error) {
      if (mounted && generation == _searchGeneration) {
        setState(() => _error = error.toString());
      }
    } finally {
      if (mounted && generation == _searchGeneration) {
        setState(() => _loading = false);
      }
    }
  }

  void _openSearch() {
    _query.text = _submittedQuery;
    final context = _navigator.currentContext!;
    final reduceEffects =
        MediaQuery.disableAnimationsOf(context) ||
        MediaQuery.highContrastOf(context);
    showGeneralDialog<void>(
      context: _navigator.currentContext!,
      barrierDismissible: true,
      barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
      barrierColor: Colors.black54,
      transitionDuration: reduceEffects
          ? Duration.zero
          : const Duration(milliseconds: 220),
      pageBuilder: (context, _, _) => SafeArea(
        child: Align(
          alignment: Alignment.topCenter,
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: Material(
                elevation: 8,
                borderRadius: BorderRadius.circular(16),
                clipBehavior: Clip.antiAlias,
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        'Search OpenStream',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 12),
                      TextField(
                        controller: _query,
                        autofocus: true,
                        textInputAction: TextInputAction.search,
                        decoration: InputDecoration(
                          hintText: 'Enter a title',
                          prefixIcon: const Icon(Icons.search),
                          suffixIcon: ValueListenableBuilder<TextEditingValue>(
                            valueListenable: _query,
                            builder: (context, value, _) => value.text.isEmpty
                                ? const SizedBox.shrink()
                                : IconButton(
                                    tooltip: 'Clear search',
                                    onPressed: _query.clear,
                                    icon: const Icon(Icons.clear),
                                  ),
                          ),
                        ),
                        onSubmitted: (_) => _search(),
                      ),
                      Wrap(
                        alignment: WrapAlignment.end,
                        children: [
                          TextButton(
                            onPressed: () => Navigator.pop(context),
                            child: const Text('Cancel'),
                          ),
                          FilledButton(
                            onPressed: _search,
                            child: const Text('Search'),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
      transitionBuilder: (context, animation, _, child) => FadeTransition(
        opacity: animation,
        child: reduceEffects
            ? child
            : BackdropFilter(
                filter: ImageFilter.blur(sigmaX: 16, sigmaY: 16),
                child: child,
              ),
      ),
    );
  }

  String _extensionErrorMessage(
    String? code,
    String? message, [
    api.ExtensionDto? extension,
  ]) {
    switch (code) {
      case 'invalid_url':
        return 'Enter a valid HTTPS URL';
      case 'unreachable':
        return 'Could not reach the extension URL';
      case 'invalid_manifest':
        return 'The extension manifest is invalid';
      case 'incompatible_version':
        return 'This extension needs a newer app version';
      case 'duplicate':
        return 'This extension is already installed';
      case 'conflict':
        return 'An extension with this id is built in';
      case 'missing_requires':
        final missing = extension?.missingRequires ?? const <String>[];
        return missing.isEmpty
            ? (message ?? 'Missing required extensions')
            : 'Missing required extensions: ${missing.join(', ')}';
      case 'builtin_immutable':
        return 'Built-in extensions update with the app';
      case 'not_found':
        return 'Extension not found';
      case 'no_update':
        return 'No update is available';
      case 'no_rollback':
        return 'No previous version to restore';
      default:
        return message ?? 'Extension action failed';
    }
  }

  void _toast(String message) {
    final context = _navigator.currentContext;
    if (context != null && context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(message)));
    }
  }

  Future<void> _addExtension() async {
    if (_addingExtension) return;
    final url = _addController.text.trim();
    if (url.isEmpty) {
      setState(() => _addError = 'Enter an extension URL');
      return;
    }
    final parsed = Uri.tryParse(url);
    if (!url.startsWith('https://') || parsed == null || parsed.host.isEmpty) {
      setState(() => _addError = 'URL must start with https://');
      return;
    }
    setState(() {
      _addingExtension = true;
      _addError = null;
    });
    try {
      final result = await widget.repository.addExtension(url);
      if (!mounted) return;
      if (result.ok) {
        _addController.clear();
        setState(() => _addError = null);
        await _load();
        _toast('Added ${result.extension_?.name ?? 'extension'}');
      } else {
        setState(
          () => _addError = _extensionErrorMessage(
            result.errorCode,
            result.errorMessage,
            result.extension_,
          ),
        );
      }
    } catch (error) {
      if (mounted) {
        setState(() => _addError = 'Could not add extension: $error');
      }
    } finally {
      if (mounted) setState(() => _addingExtension = false);
    }
  }

  Future<void> _setExtensionEnabled(
    api.ExtensionDto extension,
    bool enabled,
  ) async {
    if (_busyExtensions.contains(extension.id)) return;
    setState(() => _busyExtensions.add(extension.id));
    try {
      final result = await widget.repository.setExtensionEnabled(
        extension.id,
        enabled: enabled,
      );
      await _load();
      if (result.ok) {
        _toast('${extension.name} ${enabled ? 'enabled' : 'disabled'}');
      } else {
        _toast(_extensionErrorMessage(result.errorCode, result.errorMessage));
      }
    } catch (error) {
      _toast('Could not update extension: $error');
    } finally {
      if (mounted) setState(() => _busyExtensions.remove(extension.id));
    }
  }

  Future<void> _setExtensionSelected(
    api.ExtensionDto extension,
    bool selected,
  ) async {
    if (_busyExtensions.contains(extension.id)) return;
    setState(() => _busyExtensions.add(extension.id));
    try {
      final result = await widget.repository.setExtensionSelected(
        extension.id,
        selected: selected,
      );
      await _load();
      if (!result.ok) {
        _toast(
          _extensionErrorMessage(
            result.errorCode,
            result.errorMessage,
            extension,
          ),
        );
      }
    } catch (error) {
      _toast('Could not update selection: $error');
    } finally {
      if (mounted) setState(() => _busyExtensions.remove(extension.id));
    }
  }

  void _toggleSelection(api.ExtensionDto extension) {
    if (_busyExtensions.contains(extension.id)) return;
    if (!extension.enabled) {
      _toast('Enable this extension to search it');
      return;
    }
    if (extension.missingRequires.isNotEmpty) {
      _toast(
        'Missing required extensions: ${extension.missingRequires.join(', ')}',
      );
      return;
    }
    _setExtensionSelected(extension, !extension.selected);
  }

  Future<void> _confirmRemove(api.ExtensionDto extension) async {
    final context = _navigator.currentContext;
    if (context == null || !context.mounted) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text('Remove ${extension.name}?'),
        content: const Text(
          'This removes the extension, its cache, and its saved settings from OpenStream.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(dialogContext).colorScheme.error,
              foregroundColor: Theme.of(dialogContext).colorScheme.onError,
            ),
            onPressed: () => Navigator.pop(dialogContext, true),
            child: const Text('Remove'),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    setState(() {
      _busyExtensions.add(extension.id);
      if (_managed == extension.id) _managed = null;
    });
    try {
      final result = await widget.repository.removeExtension(extension.id);
      await _load();
      if (result.ok) {
        _toast('Removed ${extension.name}');
      } else {
        _toast(_extensionErrorMessage(result.errorCode, result.errorMessage));
      }
    } catch (error) {
      _toast('Could not remove extension: $error');
    } finally {
      if (mounted) setState(() => _busyExtensions.remove(extension.id));
    }
  }

  Future<void> _applyUpdates(List<String> ids) async {
    if (ids.isEmpty) return;
    setState(() => _busyExtensions.addAll(ids));
    try {
      final results = await widget.repository.updateExtensions(ids);
      await _load();
      final failed = results.where((result) => !result.ok).toList();
      if (failed.isEmpty) {
        final updated = results
            .map((result) => result.extension_?.version)
            .whereType<String>()
            .firstOrNull;
        _toast(
          results.length == 1 && updated != null
              ? 'Updated extension to $updated'
              : 'Updated ${results.length} extensions',
        );
      } else {
        final first = failed.first;
        _toast(
          'Update failed for ${first.id}: ${_extensionErrorMessage(first.errorCode, first.errorMessage)}',
        );
      }
    } catch (error) {
      _toast('Update failed: $error');
    } finally {
      if (mounted) setState(() => _busyExtensions.removeAll(ids));
    }
  }

  Future<void> _updateExtension(api.ExtensionDto extension) async {
    if (extension.kind != 'recipe' || extension.updateAvailable == null) return;
    final context = _navigator.currentContext;
    if (context == null || !context.mounted) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text('Update ${extension.name}?'),
        content: Text(
          'Version ${extension.updateAvailable} will be installed from its update URL.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(dialogContext, true),
            child: const Text('Update'),
          ),
        ],
      ),
    );
    if (confirmed == true) await _applyUpdates([extension.id]);
  }

  Future<void> _checkExtensionUpdates() async {
    if (_checkingExtensions) return;
    setState(() => _checkingExtensions = true);
    List<api.UpdateInfoDto> updates;
    try {
      updates = await widget.repository.checkExtensionUpdates();
    } catch (error) {
      _toast('Update check failed: $error');
      return;
    } finally {
      if (mounted) setState(() => _checkingExtensions = false);
    }
    if (!mounted) return;
    if (updates.isEmpty) {
      _toast('All extensions are up to date');
      return;
    }
    final names = {for (final item in _extensions) item.id: item.name};
    final context = _navigator.currentContext;
    if (context == null || !context.mounted) return;
    final apply = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: const Text('Update extensions?'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final update in updates)
              ListTile(
                dense: true,
                contentPadding: EdgeInsets.zero,
                title: Text(names[update.id] ?? update.id),
                subtitle: Text(
                  '${update.currentVersion} → ${update.newVersion}',
                ),
              ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(dialogContext, true),
            child: const Text('Update'),
          ),
        ],
      ),
    );
    if (apply == true) {
      await _applyUpdates(updates.map((update) => update.id).toList());
    }
  }

  Future<void> _saveSettings(api.SettingsDto settings) async {
    try {
      await widget.repository.saveSettings(settings);
      if (mounted) setState(() => _settings = settings);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _resolve(api.SearchItemDto item) async {
    try {
      var flow = await widget.repository.beginFlow(item);
      while (flow.kind == 'choice' && flow.token != null) {
        final token = flow.token!;
        if (!mounted) {
          await widget.repository.cancelFlow(token);
          return;
        }
        final context = _navigator.currentContext!;
        if (!context.mounted) {
          await widget.repository.cancelFlow(token);
          return;
        }
        final choice = await showModalBottomSheet<String>(
          context: context,
          showDragHandle: true,
          builder: (sheetContext) => SafeArea(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Padding(
                  padding: const EdgeInsets.all(16),
                  child: Text(
                    flow.title ?? 'Choose an option',
                    style: Theme.of(sheetContext).textTheme.titleLarge,
                  ),
                ),
                Flexible(
                  child: ListView(
                    shrinkWrap: true,
                    children: [
                      for (final option in flow.options)
                        ListTile(
                          title: Text(option.label),
                          onTap: () => Navigator.pop(sheetContext, option.id),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
        if (choice == null) {
          await widget.repository.cancelFlow(token);
          return;
        }
        flow = await widget.repository.continueFlow(token, choice);
      }
      if (!mounted) return;
      final media = flow.media;
      final context = _navigator.currentContext!;
      if (!context.mounted) return;
      if (media == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('No playable media was returned')),
        );
        return;
      }
      await showModalBottomSheet<void>(
        context: context,
        showDragHandle: true,
        builder: (sheetContext) => SafeArea(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  media.title,
                  style: Theme.of(sheetContext).textTheme.titleLarge,
                ),
                if (media.headersRequired)
                  const Padding(
                    padding: EdgeInsets.symmetric(vertical: 12),
                    child: Text(
                      'External apps may not receive the required request headers.',
                    ),
                  ),
                const SizedBox(height: 16),
                FilledButton.icon(
                  onPressed: () async {
                    Navigator.pop(sheetContext);
                    final opened = await launchUrl(
                      Uri.parse(media.url),
                      mode: LaunchMode.externalApplication,
                    );
                    if (!opened && context.mounted) {
                      ScaffoldMessenger.of(context).showSnackBar(
                        const SnackBar(
                          content: Text('Could not open the link'),
                        ),
                      );
                    }
                  },
                  icon: const Icon(Icons.open_in_new),
                  label: const Text('Open externally'),
                ),
                if (media.kind == 'media' && !media.headersRequired)
                  TextButton.icon(
                    onPressed: () {
                      Navigator.pop(sheetContext);
                      _startDownload(media);
                    },
                    icon: const Icon(Icons.download),
                    label: const Text('Download'),
                  ),
              ],
            ),
          ),
        ),
      );
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  void _settingsSheet() {
    showModalBottomSheet<void>(
      context: _navigator.currentContext!,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (context) => StatefulBuilder(
        builder: (context, refresh) => SafeArea(
          child: SingleChildScrollView(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    'Appearance',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                  const SizedBox(height: 16),
                  Wrap(
                    spacing: 8,
                    children: ['dark', 'light', 'system']
                        .map(
                          (mode) => ChoiceChip(
                            label: Text(
                              mode[0].toUpperCase() + mode.substring(1),
                            ),
                            selected: _settings.theme == mode,
                            onSelected: (_) async {
                              await _saveSettings(
                                api.SettingsDto(
                                  theme: mode,
                                  accent: _settings.accent,
                                  searchLimit: _settings.searchLimit,
                                ),
                              );
                              if (context.mounted) {
                                refresh(() {});
                              }
                            },
                          ),
                        )
                        .toList(),
                  ),
                  const SizedBox(height: 16),
                  const Text('Accent'),
                  Wrap(
                    spacing: 8,
                    children:
                        [
                              'brand',
                              'lime',
                              'sky',
                              'orange',
                              'violet',
                              'pink',
                              'red',
                              'teal',
                              'gold',
                            ]
                            .map(
                              (accent) => ChoiceChip(
                                label: Text(accent),
                                selected: _settings.accent == accent,
                                onSelected: (_) async {
                                  await _saveSettings(
                                    api.SettingsDto(
                                      theme: _settings.theme,
                                      accent: accent,
                                      searchLimit: _settings.searchLimit,
                                    ),
                                  );
                                  if (context.mounted) {
                                    refresh(() {});
                                  }
                                },
                              ),
                            )
                            .toList(),
                  ),
                  const SizedBox(height: 16),
                  const Text('Maximum search results'),
                  Wrap(
                    spacing: 8,
                    children: [25, 50, 100, 200]
                        .map(
                          (limit) => ChoiceChip(
                            label: Text('$limit'),
                            selected: _settings.searchLimit == limit,
                            onSelected: (_) async {
                              await _saveSettings(
                                api.SettingsDto(
                                  theme: _settings.theme,
                                  accent: _settings.accent,
                                  searchLimit: limit,
                                ),
                              );
                              if (context.mounted) refresh(() {});
                            },
                          ),
                        )
                        .toList(),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _sidebar(StreamColors colors) => Material(
    color: colors.elevated,
    child: SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 8, 8),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    'Extensions',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
                IconButton(
                  tooltip: 'Check for extension updates',
                  onPressed: _checkingExtensions || _addingExtension
                      ? null
                      : _checkExtensionUpdates,
                  icon: _checkingExtensions
                      ? const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.refresh),
                ),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: TextField(
              controller: _addController,
              enabled: !_addingExtension,
              textInputAction: TextInputAction.done,
              decoration: InputDecoration(
                hintText: 'Add extension by URL',
                errorText: _addError,
                prefixIcon: const Icon(Icons.link),
                suffixIcon: _addingExtension
                    ? const Padding(
                        padding: EdgeInsets.all(12),
                        child: SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        ),
                      )
                    : IconButton(
                        tooltip: 'Add extension',
                        onPressed: _addExtension,
                        icon: const Icon(Icons.send),
                      ),
              ),
              onSubmitted: (_) => _addExtension(),
            ),
          ),
          Divider(height: 1, color: colors.line),
          Expanded(
            child: RefreshIndicator(
              onRefresh: _checkExtensionUpdates,
              child: _extensions.isEmpty
                  ? ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      children: const [
                        SizedBox(height: 120),
                        Center(
                          child: Padding(
                            padding: EdgeInsets.all(20),
                            child: Text(
                              'No extensions installed yet.',
                              textAlign: TextAlign.center,
                            ),
                          ),
                        ),
                      ],
                    )
                  : ListView.builder(
                      physics: const AlwaysScrollableScrollPhysics(),
                      itemCount: _extensions.length,
                      itemBuilder: (context, index) {
                        final item = _extensions[index];
                        final busy = _busyExtensions.contains(item.id);
                        final missing = item.missingRequires;
                        final state = !item.enabled
                            ? 'Disabled'
                            : item.selected
                            ? 'Selected for search'
                            : 'Not selected';
                        final kind = item.kind == 'builtin'
                            ? 'Built-in'
                            : 'Added';
                        final monogram =
                            item.monogram ??
                            (item.name.isEmpty
                                ? '?'
                                : item.name[0].toUpperCase());
                        return ListTile(
                          key: ValueKey('extension-${item.id}'),
                          leading: CircleAvatar(child: Text(monogram)),
                          title: Text(item.name),
                          subtitle: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text('${item.version} · $state'),
                              Padding(
                                padding: const EdgeInsets.only(top: 2),
                                child: Text(
                                  missing.isEmpty
                                      ? kind
                                      : '$kind · Missing: ${missing.join(', ')}',
                                  style: Theme.of(context).textTheme.bodySmall
                                      ?.copyWith(
                                        color: missing.isEmpty
                                            ? colors.secondary
                                            : Theme.of(context)
                                                  .colorScheme
                                                  .error,
                                      ),
                                ),
                              ),
                            ],
                          ),
                          trailing: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (busy)
                                const Padding(
                                  padding: EdgeInsets.only(right: 6),
                                  child: SizedBox(
                                    width: 16,
                                    height: 16,
                                    child: CircularProgressIndicator(
                                      strokeWidth: 2,
                                    ),
                                  ),
                                ),
                              if (item.updateAvailable != null)
                                Tooltip(
                                  message:
                                      'Update available: ${item.updateAvailable}',
                                  child: Icon(
                                    Icons.fiber_manual_record,
                                    size: 10,
                                    color: Theme.of(context)
                                        .colorScheme
                                        .primary,
                                  ),
                                ),
                              if (item.enabled &&
                                  item.selected &&
                                  missing.isEmpty)
                                Padding(
                                  padding: const EdgeInsets.only(left: 4),
                                  child: Icon(
                                    Icons.check,
                                    size: 18,
                                    color: Theme.of(context)
                                        .colorScheme
                                        .primary,
                                  ),
                                ),
                              IconButton(
                                tooltip: 'Manage ${item.name}',
                                onPressed: busy
                                    ? null
                                    : () => setState(() => _managed = item.id),
                                icon: const Icon(Icons.more_vert),
                              ),
                            ],
                          ),
                          selected:
                              _managed == item.id ||
                              (item.enabled && item.selected),
                          onTap: busy
                              ? null
                              : () {
                                  if (_managed != null) {
                                    setState(
                                      () => _managed = _managed == item.id
                                          ? null
                                          : item.id,
                                    );
                                  } else {
                                    _toggleSelection(item);
                                  }
                                },
                          onLongPress: busy
                              ? null
                              : () => setState(() => _managed = item.id),
                        );
                      },
                    ),
            ),
          ),
          if (_managed != null)
            for (final item in _extensions.where((e) => e.id == _managed))
              Container(
                padding: const EdgeInsets.fromLTRB(12, 8, 12, 12),
                decoration: BoxDecoration(
                  border: Border(top: BorderSide(color: colors.line)),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (item.missingRequires.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 6),
                        child: Text(
                          'Missing required extensions: ${item.missingRequires.join(', ')}',
                          style: Theme.of(context).textTheme.bodySmall
                              ?.copyWith(
                                color: Theme.of(context).colorScheme.error,
                              ),
                        ),
                      ),
                    if (item.kind == 'builtin')
                      Padding(
                        padding: const EdgeInsets.only(bottom: 6),
                        child: Text(
                          'Updates with app',
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ),
                    Wrap(
                      spacing: 4,
                      runSpacing: 4,
                      alignment: WrapAlignment.spaceEvenly,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        Tooltip(
                          message: item.kind == 'builtin'
                              ? 'Updates with app'
                              : 'Update extension',
                          child: TextButton.icon(
                            onPressed:
                                item.kind == 'recipe' &&
                                    item.updateAvailable != null &&
                                    !_busyExtensions.contains(item.id)
                                ? () => _updateExtension(item)
                                : null,
                            icon: const Icon(Icons.system_update_alt, size: 18),
                            label: Text(
                              item.updateAvailable != null
                                  ? 'Update ${item.updateAvailable}'
                                  : 'Update',
                            ),
                          ),
                        ),
                        TextButton.icon(
                          onPressed: _busyExtensions.contains(item.id)
                              ? null
                              : () => _setExtensionEnabled(item, !item.enabled),
                          icon: Icon(
                            item.enabled
                                ? Icons.pause_circle_outline
                                : Icons.play_circle_outline,
                            size: 18,
                          ),
                          label: Text(item.enabled ? 'Disable' : 'Enable'),
                        ),
                        if (item.kind != 'builtin')
                          TextButton.icon(
                            onPressed: _busyExtensions.contains(item.id)
                                ? null
                                : () => _confirmRemove(item),
                            icon: const Icon(Icons.delete_outline, size: 18),
                            label: const Text('Remove'),
                          ),
                        IconButton(
                          tooltip: 'Close manage bar',
                          onPressed: () => setState(() => _managed = null),
                          icon: const Icon(Icons.close),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
          Divider(height: 1, color: colors.line),
          ListTile(
            leading: const Icon(Icons.tune),
            title: const Text('Settings'),
            onTap: _settingsSheet,
          ),
        ],
      ),
    ),
  );

  Widget _mainPane(StreamColors colors) {
    final all = _results?.results ?? [];
    final items = filterResults(
      all,
      text: _filter,
      source: _sourceFilter,
      year: _yearFilter,
      sort: _sort,
    );
    final sources = all.map((e) => e.source).toSet().toList()..sort();
    final years = all.map((e) => e.year).whereType<int>().toSet().toList()
      ..sort((a, b) => b.compareTo(a));
    return Stack(
      children: [
        if (_loading)
          const Center(child: CircularProgressIndicator())
        else if (_error != null)
          Center(
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(_error!, textAlign: TextAlign.center),
                  TextButton(
                    onPressed: () => _submittedQuery.isEmpty
                        ? _load()
                        : _runSearch(_submittedQuery),
                    child: const Text('Retry'),
                  ),
                ],
              ),
            ),
          )
        else if (_results == null)
          Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.travel_explore, size: 56, color: colors.ink),
                const SizedBox(height: 16),
                TextButton(
                  onPressed: _openSearch,
                  child: Text(
                    'Tap here to search',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
                const SizedBox(height: 8),
                Text(
                  'Discover media across your extensions',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ],
            ),
          )
        else
          Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1100),
              child: Column(
                children: [
                  Padding(
                    padding: const EdgeInsets.all(16),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                _submittedQuery,
                                style: Theme.of(context).textTheme.titleLarge,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                            TextButton(
                              onPressed: _openSearch,
                              child: const Text('Edit'),
                            ),
                          ],
                        ),
                        Wrap(
                          spacing: 8,
                          children: [
                            PopupMenuButton<String>(
                              tooltip: 'Filter by source',
                              initialValue: _sourceFilter ?? '',
                              onSelected: (value) => setState(
                                () => _sourceFilter = value.isEmpty
                                    ? null
                                    : value,
                              ),
                              itemBuilder: (_) => [
                                const PopupMenuItem(
                                  value: '',
                                  child: Text('All sources'),
                                ),
                                for (final source in sources)
                                  PopupMenuItem(
                                    value: source,
                                    child: Text(source),
                                  ),
                              ],
                              child: Chip(
                                label: Text(_sourceFilter ?? 'All sources'),
                              ),
                            ),
                            PopupMenuButton<int>(
                              tooltip: 'Filter by year',
                              onSelected: (value) => setState(
                                () => _yearFilter = value == 0 ? null : value,
                              ),
                              itemBuilder: (_) => [
                                const PopupMenuItem(
                                  value: 0,
                                  child: Text('Any year'),
                                ),
                                for (final year in years)
                                  PopupMenuItem(
                                    value: year,
                                    child: Text('$year'),
                                  ),
                              ],
                              child: Chip(
                                label: Text(
                                  _yearFilter?.toString() ?? 'Any year',
                                ),
                              ),
                            ),
                            PopupMenuButton<ResultSort>(
                              tooltip: 'Sort results',
                              initialValue: _sort,
                              onSelected: (value) =>
                                  setState(() => _sort = value),
                              itemBuilder: (_) => [
                                for (final sort in ResultSort.values)
                                  PopupMenuItem(
                                    value: sort,
                                    child: Text(sort.name),
                                  ),
                              ],
                              child: Chip(label: Text('Sort: ${_sort.name}')),
                            ),
                            if (_sourceFilter != null ||
                                _yearFilter != null ||
                                _sort != ResultSort.relevance ||
                                _filter.isNotEmpty)
                              TextButton(
                                onPressed: () => setState(() {
                                  _sourceFilter = null;
                                  _yearFilter = null;
                                  _sort = ResultSort.relevance;
                                  _filter = '';
                                  _filterController.clear();
                                }),
                                child: const Text('Clear filters'),
                              ),
                          ],
                        ),
                        TextField(
                          controller: _filterController,
                          decoration: InputDecoration(
                            hintText: 'Filter results',
                            prefixIcon: const Icon(Icons.filter_list),
                            suffixIcon: _filter.isEmpty
                                ? null
                                : IconButton(
                                    tooltip: 'Clear filter',
                                    onPressed: () => setState(() {
                                      _filter = '';
                                      _filterController.clear();
                                    }),
                                    icon: const Icon(Icons.clear),
                                  ),
                          ),
                          onChanged: (value) => setState(() => _filter = value),
                        ),
                        Padding(
                          padding: const EdgeInsets.only(top: 8),
                          child: Row(
                            children: [
                              Flexible(
                                child: Text(
                                  _coverageSummary(items.length),
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              if (_results!.coverage.isNotEmpty)
                                TextButton(
                                  onPressed: _coverageDialog,
                                  child: Text(
                                    'Sources (${_results!.coverage.length})',
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  Expanded(
                    child: items.isEmpty
                        ? Center(
                            child: Text(
                              all.isEmpty
                                  ? 'No results found'
                                  : 'No results match your filters',
                            ),
                          )
                        : ListView.builder(
                            itemCount: items.length,
                            itemBuilder: (context, index) {
                              final item = items[index];
                              return ListTile(
                                title: Text(item.title),
                                leading: CircleAvatar(
                                  child: Text(
                                    item.title.isEmpty
                                        ? '?'
                                        : item.title[0].toUpperCase(),
                                  ),
                                ),
                                subtitle: Text(
                                  [
                                    if (item.year != null) '${item.year}',
                                    item.source,
                                  ].join(' · '),
                                ),
                                trailing: const Icon(Icons.chevron_right),
                                onTap: () => _resolve(item),
                              );
                            },
                          ),
                  ),
                ],
              ),
            ),
          ),
        Positioned(
          right: 20,
          bottom: 88,
          child: ValueListenableBuilder<List<api.DownloadDto>>(
            valueListenable: _downloads,
            builder: (context, downloads, _) {
              final active = downloads
                  .where((item) => item.state == 'downloading')
                  .length;
              if (active == 0) return const SizedBox.shrink();
              return Material(
                elevation: 3,
                borderRadius: BorderRadius.circular(24),
                child: TextButton.icon(
                  onPressed: _downloadsSheet,
                  icon: const Icon(Icons.downloading),
                  label: Text('$active downloading'),
                ),
              );
            },
          ),
        ),
        if (!_loading && _error == null && _results == null)
          Positioned(
            right: 55,
            bottom: 78,
            child: CurlyArrow(color: colors.ink),
          ),
        Positioned(
          right: 20,
          bottom: 20,
          child: FloatingActionButton(
            onPressed: _openSearch,
            tooltip: 'Search',
            child: const Icon(Icons.search),
          ),
        ),
      ],
    );
  }

  String _coverageSummary(int count) {
    final coverage = _results?.coverage ?? [];
    final timedOut = coverage.where((item) => item.status == 'timeout').length;
    final failed = coverage.where((item) => item.status == 'error').length;
    return [
      '$count results',
      if (timedOut > 0)
        '$timedOut ${timedOut == 1 ? 'source' : 'sources'} timed out',
      if (failed > 0) '$failed ${failed == 1 ? 'source' : 'sources'} failed',
      if (_results?.truncated ?? false) 'Results limited',
    ].join(' · ');
  }

  @override
  Widget build(BuildContext context) {
    final dark =
        _settings.theme == 'dark' ||
        (_settings.theme == 'system' &&
            MediaQuery.platformBrightnessOf(context) == Brightness.dark);
    final colors = StreamColors(dark, _settings.accent);
    return MaterialApp(
      title: 'OpenStream',
      navigatorKey: _navigator,
      theme: colors.theme,
      home: LayoutBuilder(
        builder: (context, constraints) {
          final wide = constraints.maxWidth >= 720;
          return Scaffold(
            drawer: wide ? null : Drawer(child: _sidebar(colors)),
            appBar: AppBar(
              title: const Text('OpenStream'),
              actions: [
                IconButton(
                  tooltip: 'Update app',
                  onPressed: _checkingUpdate ? null : _checkAppUpdate,
                  icon: _checkingUpdate
                      ? const SizedBox(
                          width: 20,
                          height: 20,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.system_update_alt),
                ),
                IconButton(
                  tooltip: 'Downloads',
                  onPressed: _downloadsSheet,
                  icon: const Icon(Icons.download),
                ),
                IconButton(
                  tooltip: 'Settings',
                  onPressed: _settingsSheet,
                  icon: const Icon(Icons.tune),
                ),
              ],
            ),
            body: wide
                ? Row(
                    children: [
                      SizedBox(width: 296, child: _sidebar(colors)),
                      VerticalDivider(width: 1, color: colors.line),
                      Expanded(child: _mainPane(colors)),
                    ],
                  )
                : _mainPane(colors),
          );
        },
      ),
    );
  }
}
