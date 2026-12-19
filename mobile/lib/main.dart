import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';

void main() => runApp(const RecordlyMobile());

class RecordlyMobile extends StatelessWidget {
  const RecordlyMobile({super.key});

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Recordly Mobile',
    theme: ThemeData(colorSchemeSeed: Colors.indigo, useMaterial3: true),
    darkTheme: ThemeData.dark(useMaterial3: true),
    home: const RecordlyHome(),
  );
}

class RecordlyHome extends StatefulWidget {
  const RecordlyHome({super.key});

  @override
  State<RecordlyHome> createState() => _RecordlyHomeState();
}

class _RecordlyHomeState extends State<RecordlyHome> {
  final List<PlatformFile> clips = [];
  String status = 'Import a video to begin';

  Future<void> importClip() async {
    final result = await FilePicker.platform.pickFiles(
      type: FileType.video,
      allowMultiple: true,
    );
    if (!mounted || result == null) return;
    setState(() {
      clips.addAll(result.files);
      status = '${clips.length} clip(s) in your library';
    });
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Recordly')),
    body: SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const Padding(
            padding: EdgeInsets.all(16),
            child: Text('Recordings & clips',
              style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold)),
          ),
          Expanded(
            child: clips.isEmpty
                ? const Center(child: Text('No videos imported yet'))
                : ListView.builder(
                    itemCount: clips.length,
                    itemBuilder: (context, index) => ListTile(
                      leading: const Icon(Icons.movie_outlined),
                      title: Text(clips[index].name),
                      subtitle: Text('${clips[index].size} bytes'),
                    ),
                  ),
          ),
          Padding(
            padding: const EdgeInsets.all(16),
            child: Text(status, textAlign: TextAlign.center),
          ),
          Padding(
            padding: const EdgeInsets.all(16),
            child: FilledButton.icon(
              onPressed: importClip,
              icon: const Icon(Icons.video_library),
              label: const Text('Import video'),
            ),
          ),
        ],
      ),
    ),
  );
}
