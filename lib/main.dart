import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'data/openstream_repository.dart';
import 'features/openstream_app.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    final data = await getApplicationSupportDirectory();
    final cache = await getApplicationCacheDirectory();
    var downloads = data;
    try {
      downloads = await getDownloadsDirectory() ?? data;
    } on UnsupportedError {
      // Mobile platforms can use the app's document directory.
    }
    final repository = await RustOpenStreamRepository.initialize(
      data: data.path,
      cache: cache.path,
      downloads: downloads.path,
    );
    runApp(OpenStreamApp(repository: repository));
  } catch (error) {
    runApp(
      MaterialApp(
        home: Scaffold(
          body: Center(child: Text('Could not start OpenStream: $error')),
        ),
      ),
    );
  }
}
