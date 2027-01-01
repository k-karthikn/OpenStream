import 'package:material_ui/material_ui.dart';

class StreamColors {
  const StreamColors(this.dark, this.accent);
  final bool dark;
  final String accent;

  Color get background => Color(dark ? 0xff000000 : 0xfff2f2f7);
  Color get elevated => Color(dark ? 0xff0e0e10 : 0xfff7f7fa);
  Color get surface => Color(dark ? 0xff1c1c1e : 0xffffffff);
  Color get surface2 => Color(dark ? 0xff2c2c2e : 0xffececef);
  Color get label => Color(dark ? 0xffffffff : 0xff000000);
  Color get secondary => Color(dark ? 0xffb5b5bf : 0xff55555e);
  Color get line => Color(dark ? 0xff38383a : 0xffd9d9df);

  static const _fills = {
    'brand': [0xffa3e635, 0xff84cc16, 0xff4a7a0e],
    'lime': [0xff30d158, 0xff34c759, 0xff1a7f37],
    'sky': [0xff0a84ff, 0xff007aff, 0xff0062cc],
    'orange': [0xffff9f0a, 0xffff9500, 0xffa85200],
    'violet': [0xffbf5af2, 0xffaf52de, 0xff8944ab],
    'pink': [0xffff375f, 0xffff2d55, 0xffd70036],
    'red': [0xffff453a, 0xffff3b30, 0xffd70015],
    'teal': [0xff40c8e0, 0xff30b0c7, 0xff0071a4],
    'gold': [0xffffd60a, 0xffffcc00, 0xff8f5e00],
  };
  List<int> get _values => _fills[accent] ?? _fills['brand']!;
  Color get fill => Color(_values[dark ? 0 : 1]);
  Color get ink => Color(_values[dark ? 0 : 2]);
  Color get onFill {
    const light = Color(0xffffffff);
    const darkText = Color(0xff0c0e12);
    double contrast(Color text) {
      final a = text.computeLuminance();
      final b = fill.computeLuminance();
      return a > b ? (a + 0.05) / (b + 0.05) : (b + 0.05) / (a + 0.05);
    }

    return contrast(light) >= contrast(darkText) ? light : darkText;
  }

  ThemeData get theme => ThemeData(
    brightness: dark ? Brightness.dark : Brightness.light,
    scaffoldBackgroundColor: background,
    colorScheme: ColorScheme.fromSeed(
      seedColor: fill,
      brightness: dark ? Brightness.dark : Brightness.light,
      surface: surface,
      primary: fill,
      onPrimary: onFill,
    ),
    useMaterial3: true,
    dividerColor: line,
    textTheme: TextTheme(
      bodyLarge: TextStyle(fontSize: 17, height: 1.29, color: label),
      bodyMedium: TextStyle(fontSize: 15, height: 1.33, color: label),
      titleLarge: TextStyle(
        fontSize: 22,
        height: 1.2,
        fontWeight: FontWeight.w600,
        color: label,
      ),
      titleMedium: TextStyle(
        fontSize: 17,
        fontWeight: FontWeight.w600,
        color: label,
      ),
      bodySmall: TextStyle(fontSize: 13, height: 1.38, color: secondary),
      labelSmall: TextStyle(fontSize: 12, color: secondary),
    ),
  );
}
