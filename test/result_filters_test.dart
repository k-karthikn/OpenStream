import 'package:flutter_test/flutter_test.dart';
import 'package:openstream/features/result_filters.dart';
import 'package:openstream/src/rust/api.dart' as api;

void main() {
  const results = [
    api.SearchItemDto(title: 'Beta', url: 'b', source: 'one', year: 2020),
    api.SearchItemDto(title: 'Alpha', url: 'a', source: 'two', year: 2024),
    api.SearchItemDto(title: 'Beta Two', url: 'c', source: 'two'),
  ];

  test('filters locally by title, source and year', () {
    expect(filterResults(results, text: ' beta ').length, 2);
    expect(
      filterResults(results, source: 'two', year: 2024).single.title,
      'Alpha',
    );
    expect(filterResults(results, source: 'one', year: 2024), isEmpty);
  });

  test('sorts without changing the original results', () {
    expect(filterResults(results, sort: ResultSort.title).first.title, 'Alpha');
    expect(filterResults(results, sort: ResultSort.year).first.title, 'Alpha');
    expect(filterResults(results).first.title, 'Beta');
  });
}
