import 'package:flutter/services.dart';

class NativeMedia {
  static const _channel = MethodChannel('dev.recordlyport/media');
  Future<void> start(bool microphone) async {
    await _channel.invokeMethod<void>('start', {'microphone': microphone});
  }
  Future<void> stop() async => _channel.invokeMethod<void>('stop');
  Future<Map<String, dynamic>> status() async =>
      Map<String, dynamic>.from((await _channel.invokeMapMethod<String, dynamic>('status')) ?? {});
  Future<String> export(String input, int startMs, int endMs) async {
    final result = await _channel.invokeMethod<String>('export', {
      'path': input, 'startMs': startMs, 'endMs': endMs,
    });
    if (result == null) throw StateError('No exported file returned');
    return result;
  }
}
