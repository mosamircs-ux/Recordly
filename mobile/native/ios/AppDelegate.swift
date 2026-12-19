import Flutter
import UIKit
import ReplayKit
import AVFoundation

@main
@objc class AppDelegate: FlutterAppDelegate {
    private let recorder = RPScreenRecorder.shared()
    private var state = "idle"
    private var output: String?
    private var captureError: String?

    override func application(_ application: UIApplication,
      didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        GeneratedPluginRegistrant.register(with: self)
        if let controller = window?.rootViewController as? FlutterViewController {
            FlutterMethodChannel(name: "dev.recordlyport/media", binaryMessenger: controller.binaryMessenger)
                .setMethodCallHandler { [weak self] call, result in
                    guard let self = self else { result(FlutterError(code: "unavailable", message: "App unavailable", details: nil)); return }
                    self.handle(call, result: result)
                }
        }
        return super.application(application, didFinishLaunchingWithOptions: launchOptions)
    }

    private func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
        let args = call.arguments as? [String: Any] ?? [:]
        switch call.method {
        case "status":
            if state == "recording" && !recorder.isRecording {
                state = "failed"
                captureError = "Recording was interrupted by the system"
            }
            var response: [String: Any] = ["state": state]
            if let output = output { response["path"] = output }
            if let captureError = captureError { response["error"] = captureError }
            result(response)
        case "start":
            guard recorder.isAvailable && state != "recording" && state != "starting" && state != "stopping" else {
                result(FlutterError(code: "capture_unavailable", message: "ReplayKit is unavailable or busy", details: nil))
                return
            }
            state = "starting"
            output = nil
            captureError = nil
            recorder.isMicrophoneEnabled = args["microphone"] as? Bool ?? false
            recorder.startRecording { [weak self] error in
                DispatchQueue.main.async {
                    if let error = error {
                        self?.state = "failed"
                        self?.captureError = error.localizedDescription
                        result(FlutterError(code: "capture_failed", message: error.localizedDescription, details: nil))
                    } else {
                        self?.state = "recording"
                        result(nil)
                    }
                }
            }
        case "stop":
            guard state == "recording" && recorder.isRecording else {
                result(FlutterError(code: "idle", message: "No recording in progress", details: nil)); return
            }
            state = "stopping"
            let destination = file(name: "recording")
            recorder.stopRecording(withOutput: destination) { [weak self] error in
                DispatchQueue.main.async {
                    if let error = error {
                        self?.state = "failed"
                        self?.captureError = error.localizedDescription
                        try? FileManager.default.removeItem(at: destination)
                        result(FlutterError(code: "capture_failed", message: error.localizedDescription, details: nil))
                    } else {
                        self?.state = "completed"
                        self?.output = destination.path
                        result(nil)
                    }
                }
            }
        case "export":
            guard let path = args["path"] as? String,
                  let start = args["startMs"] as? NSNumber,
                  let end = args["endMs"] as? NSNumber,
                  start.int64Value >= 0, end.int64Value > start.int64Value else {
                result(FlutterError(code: "invalid_trim", message: "Invalid source or trim range", details: nil)); return
            }
            exportClip(path: path, start: start.int64Value, end: end.int64Value, result: result)
        default: result(FlutterMethodNotImplemented)
        }
    }
    private func file(name: String) -> URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("\(name)-\(UUID().uuidString).mp4")
    }
    private func exportClip(path: String, start: Int64, end: Int64, result: @escaping FlutterResult) {
        let asset = AVURLAsset(url: URL(fileURLWithPath: path))
        guard let session = AVAssetExportSession(asset: asset, presetName: AVAssetExportPresetHighestQuality) else {
            result(FlutterError(code: "export_error", message: "Asset cannot be exported", details: nil)); return
        }
        let destination = file(name: "export")
        session.outputURL = destination
        session.outputFileType = .mp4
        session.timeRange = CMTimeRange(start: CMTime(value: start, timescale: 1000),
                                        duration: CMTime(value: end - start, timescale: 1000))
        session.shouldOptimizeForNetworkUse = true
        session.exportAsynchronously {
            DispatchQueue.main.async {
                if session.status == .completed {
                    result(destination.path)
                } else {
                    try? FileManager.default.removeItem(at: destination)
                    result(FlutterError(code: "export_error", message: session.error?.localizedDescription ?? "Export did not complete", details: nil))
                }
            }
        }
    }
}
