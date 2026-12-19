import 'dart:convert';
import 'dart:io';

class Clip {
  final String path;
  final String name;
  final int durationMs;
  final int startMs;
  final int endMs;

  Clip({required this.path, required this.name, required this.durationMs,
    this.startMs = 0, int? endMs}) : endMs = endMs ?? durationMs {
    if (durationMs <= 0 || startMs < 0 || this.endMs > durationMs ||
        startMs >= this.endMs) {
      throw ArgumentError('Invalid clip duration or trim range');
    }
  }

  Clip trim(int start, int end) => Clip(path: path, name: name,
    durationMs: durationMs, startMs: start, endMs: end);

  List<Clip> split(int position) {
    if (position <= startMs || position >= endMs) {
      throw ArgumentError('Split must be within the trim range');
    }
    return [trim(startMs, position), trim(position, endMs)];
  }

  Map<String, dynamic> toJson() => {
    'path': path, 'name': name, 'durationMs': durationMs,
    'startMs': startMs, 'endMs': endMs,
  };

  factory Clip.fromJson(Map<String, dynamic> json) => Clip(
    path: json['path'] as String, name: json['name'] as String,
    durationMs: json['durationMs'] as int, startMs: json['startMs'] as int,
    endMs: json['endMs'] as int,
  );
}

class ProjectStore {
  final Directory directory;
  ProjectStore(this.directory);
  Future<void> _pendingSave = Future.value();
  File get file => File('${directory.path}/mobile-project.json');
  Future<List<Clip>> load() async {
    if (!await file.exists()) return [];
    final data = jsonDecode(await file.readAsString()) as Map<String, dynamic>;
    if (data['version'] != 1) throw const FormatException('Unsupported project');
    return (data['clips'] as List).map((item) =>
      Clip.fromJson(Map<String, dynamic>.from(item as Map))).toList();
  }

  Future<void> save(List<Clip> clips) {
    final encoded = jsonEncode({'version': 1,
      'clips': clips.map((clip) => clip.toJson()).toList()});
    _pendingSave = _pendingSave.catchError((Object _) {}).then((_) async {
      await directory.create(recursive: true);
      final tmp = File('${file.path}.tmp');
      await tmp.writeAsString(encoded, flush: true);
      await tmp.rename(file.path);
    });
    return _pendingSave;
  }
}
