import '../src/rust/api.dart' as api;

enum ResultSort { relevance, year, title }

/// Derive visible results without issuing another search.
List<api.SearchItemDto> filterResults(
  List<api.SearchItemDto> results, {
  String text = '',
  String? source,
  int? year,
  ResultSort sort = ResultSort.relevance,
}) {
  final query = text.trim().toLowerCase();
  final visible = results.where((item) {
    return (query.isEmpty || item.title.toLowerCase().contains(query)) &&
        (source == null || item.source == source) &&
        (year == null || item.year == year);
  }).toList();
  switch (sort) {
    case ResultSort.relevance:
      break;
    case ResultSort.year:
      visible.sort((a, b) {
        final byYear = (b.year ?? -1).compareTo(a.year ?? -1);
        return byYear != 0 ? byYear : a.title.compareTo(b.title);
      });
    case ResultSort.title:
      visible.sort(
        (a, b) => a.title.toLowerCase().compareTo(b.title.toLowerCase()),
      );
  }
  return visible;
}
