import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:recordly_mobile/project.dart';

void main() {
  test('trim rejected if outside bounds', () {
    final clip = Clip(path: '/sample', name: 'Sample', durationMs: 5000);
    expect(() => clip.trim(5000, 5000), throwsArgumentError);
    expect(() => clip.trim(-1, 1000), throwsArgumentError);
    expect(() => clip.trim(2000, 6000), throwsArgumentError);
  });
  test('split preserves source and divides trimmed time range', () {
    final clip = Clip(path: '/sample', name: 'Sample', durationMs: 5000).trim(1000, 4000);
    final pieces = clip.split(2500);
    expect(pieces[0].startMs, 1000);
    expect(pieces[0].endMs, 2500);
    expect(pieces[1].startMs, 2500);
    expect(pieces[1].endMs, 4000);
    expect(pieces.every((piece) => piece.path == clip.path), isTrue);
    expect(() => clip.split(1000), throwsArgumentError);
  });
  test('trim persists over save/load and source is unchanged', () async {
    final temporary = await Directory.systemTemp.createTemp();
    try {
      final store = ProjectStore(temporary);
      final original = Clip(path: '/sample', name: 'Sample', durationMs: 5000);
      await store.save([original.trim(1000, 3000)]);
      final result = (await store.load()).single;
      expect(result.path, original.path);
      expect(result.startMs, 1000);
      expect(result.endMs, 3000);
      expect(original.startMs, 0);
      expect(original.endMs, 5000);
      await store.save([]);
      expect(await store.load(), isEmpty);
    } finally { await temporary.delete(recursive: true); }
  });
}
