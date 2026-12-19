import 'dart:async';
import 'dart:io';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';
import 'package:share_plus/share_plus.dart';
import 'package:video_player/video_player.dart';
import 'capture.dart';
import 'project.dart';

void main() => runApp(const RecordlyMobile());

class RecordlyMobile extends StatelessWidget {
  const RecordlyMobile({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'BuildFlow Capture',
    theme: ThemeData(colorSchemeSeed: const Color(0xff7568df), useMaterial3: true),
    darkTheme: ThemeData(colorSchemeSeed: const Color(0xff7568df),
      brightness: Brightness.dark, useMaterial3: true),
    home: const Editor(),
  );
}

class Editor extends StatefulWidget {
  const Editor({super.key});
  @override
  State<Editor> createState() => _EditorState();
}

class _EditorState extends State<Editor> with WidgetsBindingObserver {
  final media = NativeMedia();
  final clips = <Clip>[];
  Timer? timer;
  ProjectStore? store;
  VideoPlayerController? player;
  int selected = -1;
  String captureState = 'idle';
  String? seenPath;
  String status = 'Create a recording or import a video';
  String? captureError;
  bool microphone = false;
  bool busy = false;
  bool polling = false;
  bool loadingClip = false;
  int selectionToken = 0;
  final undoHistory = <List<Clip>>[];
  final redoHistory = <List<Clip>>[];
  List<Clip>? beforeTrim;

  void checkpoint([List<Clip>? previous]) {
    undoHistory.add(previous ?? List<Clip>.of(clips));
    if (undoHistory.length > 50) undoHistory.removeAt(0);
    redoHistory.clear();
  }

  Future<void> undo() => history(undoHistory, redoHistory);
  Future<void> redo() => history(redoHistory, undoHistory);
  Future<void> history(List<List<Clip>> from, List<List<Clip>> to) =>
      perform(() async {
        if (from.isEmpty) return;
        to.add(List<Clip>.of(clips));
        final snapshot = from.removeLast();
        ++selectionToken;
        final old = player;
        setState(() {
          clips..clear()..addAll(snapshot);
          player = null;
          selected = -1;
        });
        await old?.dispose();
        await store!.save(clips);
        if (clips.isNotEmpty) await select(0);
      });
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(load());
    timer = Timer.periodic(const Duration(milliseconds: 750), (_) => poll());
  }
  Future<void> load() async {
    try {
      final dir = await getApplicationDocumentsDirectory();
      final s = ProjectStore(dir);
      final saved = await s.load();
      if (!mounted) return;
      setState(() { store = s; clips.addAll(saved); });
      if (clips.isNotEmpty) await select(0);
    } catch (e) { message('Project load failed: $e'); }
  }
  void message(String value) {
    if (mounted) setState(() => status = value);
  }
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) unawaited(poll());
  }
  Future<void> poll() async {
    if (polling || !mounted) return;
    polling = true;
    try {
      final current = await media.status();
      if (!mounted) return;
      final state = current['state']?.toString() ?? 'idle';
      if (captureState != state) setState(() => captureState = state);
      final error = current['error']?.toString();
      if (error != null && error != captureError) {
        captureError = error;
        message('Capture: $error');
      }
      final path = current['path']?.toString();
      if (state == 'completed' && path != null && path != seenPath && store != null && !busy) {
        seenPath = path;
        if (clips.any((clip) => clip.path == path)) return;
        setState(() => busy = true);
        try { await add(path, 'Screen recording', copy: false); }
        finally { if (mounted) setState(() => busy = false); }
      }
    } catch (e) {
      if (captureState != 'unsupported') {
        if (mounted) setState(() => captureState = 'unsupported');
        message('Native capture unavailable: $e');
      }
    } finally { polling = false; }
  }
  Future<void> add(String path, String name, {bool copy = true}) async {
    if (store == null) throw StateError('Storage is not ready');
    var saved = path;
    if (copy) {
      final suffixIndex = path.lastIndexOf('.');
      final suffix = suffixIndex >= 0 ? path.substring(suffixIndex) : '.mp4';
      saved = '${store!.directory.path}/clip-${DateTime.now().microsecondsSinceEpoch}$suffix';
      await File(path).copy(saved);
    }
    final probe = VideoPlayerController.file(File(saved));
    late final int duration;
    try { await probe.initialize(); duration = probe.value.duration.inMilliseconds; }
    finally { await probe.dispose(); }
    if (!mounted) return;
    final clip = Clip(path: saved, name: name, durationMs: duration);
    checkpoint();
    setState(() => clips.add(clip));
    await store!.save(clips);
    await select(clips.length - 1);
    message('Added $name');
  }
  Future<void> select(int index) async {
    final token = ++selectionToken;
    final previous = player;
    setState(() { selected = index; player = null; loadingClip = true; });
    await previous?.dispose();
    final controller = VideoPlayerController.file(File(clips[index].path));
    try {
      await controller.initialize();
      if (!mounted || token != selectionToken) { await controller.dispose(); return; }
      await controller.seekTo(Duration(milliseconds: clips[index].startMs));
      controller.addListener(() {
        if (!mounted || player != controller) return;
        if (controller.value.isPlaying &&
            controller.value.position.inMilliseconds >= clips[selected].endMs) {
          unawaited(controller.pause());
          unawaited(controller.seekTo(Duration(milliseconds: clips[selected].startMs)));
        }
        setState(() {});
      });
      setState(() { player = controller; loadingClip = false; });
    } catch (e) {
      await controller.dispose();
      if (mounted && token == selectionToken) setState(() => loadingClip = false);
      message('Cannot open video: $e');
    }
  }
  Future<void> perform(Future<void> Function() action) async {
    if (busy || loadingClip || store == null) return;
    setState(() => busy = true);
    try { await action(); }
    catch (e) { message(e.toString()); }
    finally { if (mounted) setState(() => busy = false); }
  }
  Future<void> importClips() => perform(() async {
    final result = await FilePicker.platform.pickFiles(type: FileType.video, allowMultiple: true);
    if (result == null) return;
    for (final f in result.files) { if (f.path != null) await add(f.path!, f.name); }
  });
  Future<void> changeCapture() => perform(() async {
    if (captureState == 'recording') {
      await media.stop();
      message('Finishing recording...');
    } else {
      captureError = null;
      await media.start(microphone);
      message('Follow your system screen recording prompt');
    }
    await poll();
  });
  Future<void> export() => perform(() async {
    final chosen = clips[selected];
    message('Exporting MP4...');
    final path = await media.export(chosen.path, chosen.startMs, chosen.endMs);
    if (!mounted) return;
    message('Exported MP4: ${path.split('/').last}');
    await Share.shareXFiles([XFile(path)], text: chosen.name,
        sharePositionOrigin: const Rect.fromLTWH(1, 1, 1, 1));
  });
  String time(int ms) => Duration(milliseconds: ms).toString().split('.').first;
  Future<void> remove() => perform(() async {
    checkpoint();
    ++selectionToken;
    final old = player;
    setState(() { clips.removeAt(selected); selected = -1; player = null; });
    await old?.dispose();
    await store!.save(clips);
    if (clips.isNotEmpty) await select(0);
  });
  Future<void> split() => perform(() async {
    final pos = player?.value.position.inMilliseconds ?? 0;
    final index = selected;
    final pieces = clips[index].split(pos);
    checkpoint();
    setState(() => clips.replaceRange(index, index + 1, pieces));
    await store!.save(clips);
    await select(index + 1);
  });

  Future<void> move(int delta) => perform(() async {
    final index = selected;
    final next = index + delta;
    if (next < 0 || next >= clips.length) return;
    checkpoint();
    setState(() {
      final clip = clips.removeAt(index);
      clips.insert(next, clip);
      selected = next;
    });
    await store!.save(clips);
  });
  @override
  void dispose() {
    ++selectionToken;
    timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    unawaited(player?.dispose() ?? Future<void>.value());
    super.dispose();
  }
  @override
  Widget build(BuildContext context) {
    final clip = selected >= 0 ? clips[selected] : null;
    final active = captureState == 'recording';
    final pending = captureState == 'starting' || captureState == 'stopping';
    return Scaffold(
      appBar: AppBar(title: const Text('BuildFlow Capture'), actions: [
        IconButton(tooltip: 'Undo edit', icon: const Icon(Icons.undo),
          onPressed: busy || loadingClip || undoHistory.isEmpty ? null : undo),
        IconButton(tooltip: 'Redo edit', icon: const Icon(Icons.redo),
          onPressed: busy || loadingClip || redoHistory.isEmpty ? null : redo),
        IconButton(tooltip: 'Import video', onPressed: busy ? null : importClips,
          icon: const Icon(Icons.add_to_photos_outlined)),
      ]),
      body: SafeArea(child: ListView(padding: const EdgeInsets.all(16), children: [
        Card(child: Padding(padding: const EdgeInsets.all(14), child: Column(
          crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('Screen capture', style: Theme.of(context).textTheme.titleLarge),
            SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('Microphone'),
              value: microphone, onChanged: active || pending || busy ? null : (v) => setState(() => microphone = v)),
            FilledButton.icon(onPressed: busy || pending || captureState == 'unsupported' ? null : changeCapture,
              icon: Icon(active ? Icons.stop_circle : Icons.fiber_manual_record),
              label: Text(active ? 'Stop recording' : pending ? 'Working…'
                : Platform.isAndroid ? 'Record entire screen' : 'Start recording')),
            if (Platform.isAndroid && !active && !pending)
              const Text('Android will ask for permission. Protected content may appear black.'),
            Text('Status: $captureState'),
          ]))),
        const SizedBox(height: 14),
        Text('Clip editor', style: Theme.of(context).textTheme.titleLarge),
        const SizedBox(height: 8),
        AspectRatio(aspectRatio: player?.value.aspectRatio ?? 16 / 9,
          child: Container(color: Colors.black, child: player != null
            ? VideoPlayer(player!) : Center(child: loadingClip ? const CircularProgressIndicator()
            : const Text('Select a clip', style: TextStyle(color: Colors.white70))))),
        if (clip != null) ...[
          Row(children: [
            IconButton(onPressed: player == null ? null : () async {
              final p = player!;
              if (p.value.isPlaying) { await p.pause(); }
              else { if (p.value.position.inMilliseconds >= clip.endMs ||
                p.value.position.inMilliseconds < clip.startMs) {
                  await p.seekTo(Duration(milliseconds: clip.startMs));
                } await p.play(); }
            }, icon: Icon(player?.value.isPlaying == true ? Icons.pause : Icons.play_arrow)),
            Text('${time(player?.value.position.inMilliseconds ?? 0)} / ${time(clip.durationMs)}'),
            const Spacer(),
            IconButton(tooltip: 'Remove from project', onPressed: busy || loadingClip ? null : remove,
              icon: const Icon(Icons.delete_outline)),
          ]),
          if (player != null) Slider(
            min: 0, max: clip.durationMs.toDouble(),
            value: player!.value.position.inMilliseconds.toDouble().clamp(0, clip.durationMs.toDouble()).toDouble(),
            onChanged: (v) => player!.seekTo(Duration(milliseconds: v.round()))),
          Text('Trim: ${time(clip.startMs)} – ${time(clip.endMs)}'),
          RangeSlider(min: 0, max: clip.durationMs.toDouble(),
            values: RangeValues(clip.startMs.toDouble(), clip.endMs.toDouble()),
            onChanged: busy ? null : (v) {
              final start = v.start.round(), end = v.end.round();
              if (start >= end) return;
              setState(() => clips[selected] = clip.trim(start, end));
            }, onChangeStart: (_) => beforeTrim = List<Clip>.of(clips),
            onChangeEnd: (_) async {
              final previous = beforeTrim;
              beforeTrim = null;
              if (previous != null) setState(() => checkpoint(previous));
              try { await store!.save(clips); }
              catch (e) { message('Save failed: $e'); }
            }),
          Wrap(spacing: 8, children: [
            OutlinedButton.icon(onPressed: busy || loadingClip || player == null ||
              player!.value.position.inMilliseconds <= clip.startMs ||
              player!.value.position.inMilliseconds >= clip.endMs ? null : split,
              icon: const Icon(Icons.content_cut), label: const Text('Split at playhead')),
            IconButton(tooltip: 'Move clip earlier', icon: const Icon(Icons.arrow_upward),
              onPressed: selected == 0 || busy || loadingClip ? null : () => move(-1)),
            IconButton(tooltip: 'Move clip later', icon: const Icon(Icons.arrow_downward),
              onPressed: selected == clips.length - 1 || busy || loadingClip ? null : () => move(1)),
          ]),
          FilledButton.tonalIcon(onPressed: busy || loadingClip ? null : export,
            icon: const Icon(Icons.ios_share), label: const Text('Export & share MP4')),
        ],
        const SizedBox(height: 14),
        Text('Library', style: Theme.of(context).textTheme.titleLarge),
        if (clips.isEmpty) const Padding(padding: EdgeInsets.all(16), child: Text('No clips yet')),
        for (var i = 0; i < clips.length; i++) ListTile(
          contentPadding: EdgeInsets.zero, selected: i == selected,
          leading: const Icon(Icons.movie_outlined), title: Text(clips[i].name),
          subtitle: Text(time(clips[i].durationMs)), onTap: busy || loadingClip ? null : () => select(i)),
        OutlinedButton.icon(onPressed: busy ? null : importClips, icon: const Icon(Icons.add),
          label: const Text('Import video')),
        if (busy) const LinearProgressIndicator(),
        Padding(padding: const EdgeInsets.all(12), child: Text(status)),
      ])),
    );
  }
}
