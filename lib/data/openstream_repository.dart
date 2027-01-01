import 'dart:convert';

import 'package:flutter/services.dart';

import '../src/rust/api.dart' as api;
import '../src/rust/frb_generated.dart';

abstract interface class OpenStreamRepository {
  Future<api.SettingsDto> settings();
  Future<void> saveSettings(api.SettingsDto settings);
  Future<List<api.ExtensionDto>> extensions();
  Future<void> setExtension(
    api.ExtensionDto extension, {
    required bool enabled,
    required bool selected,
  });
  Future<api.SearchResponseDto> search(String query, int? year);
  Future<api.FlowDto> beginFlow(api.SearchItemDto item);
  Future<api.FlowDto> continueFlow(int token, String choice);
  Future<void> cancelFlow(int token);
  Future<BigInt> startDownload(String url, String title);
  Future<List<api.DownloadDto>> downloads();
  Future<bool> cancelDownload(BigInt id);
  Future<api.AppUpdateDto?> checkAppUpdate();
}

class RustOpenStreamRepository implements OpenStreamRepository {
  RustOpenStreamRepository(this.dataDirectory);
  final String dataDirectory;
  String get settingsPath => '$dataDirectory/settings.json';

  static Future<RustOpenStreamRepository> initialize({
    required String data,
    required String cache,
    required String downloads,
  }) async {
    await RustLib.init();
    await api.initialize(data: data, cache: cache, downloads: downloads);
    return RustOpenStreamRepository(data);
  }

  @override
  Future<api.SettingsDto> settings() => api.loadSettings(path: settingsPath);
  @override
  Future<void> saveSettings(api.SettingsDto settings) =>
      api.saveSettings(path: settingsPath, settings: settings);
  @override
  Future<List<api.ExtensionDto>> extensions() => api.listExtensions();
  @override
  Future<void> setExtension(
    api.ExtensionDto extension, {
    required bool enabled,
    required bool selected,
  }) => api.setExtensionState(
    id: extension.id,
    enabled: enabled,
    selected: selected,
  );
  @override
  Future<api.SearchResponseDto> search(String query, int? year) =>
      api.search(query: query, year: year, limit: 0xffffffff);
  @override
  Future<api.FlowDto> beginFlow(api.SearchItemDto item) =>
      api.beginFlow(item: item);
  @override
  Future<api.FlowDto> continueFlow(int token, String choice) =>
      api.continueFlow(token: token, choice: choice);
  @override
  Future<void> cancelFlow(int token) => api.cancelFlow(token: token);
  @override
  Future<BigInt> startDownload(String url, String title) =>
      api.startDownload(url: url, title: title);
  @override
  Future<List<api.DownloadDto>> downloads() => api.listDownloads();
  @override
  Future<bool> cancelDownload(BigInt id) => api.cancelDownload(id: id);
  @override
  Future<api.AppUpdateDto?> checkAppUpdate() async {
    final config = jsonDecode(
      await rootBundle.loadString('assets/release-feed.json'),
    ) as Map<String, dynamic>;
    return api.checkAppUpdate(feed: config['feed'] as String);
  }
}
