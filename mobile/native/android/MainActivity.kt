package dev.recordlyport.recordly_mobile

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.util.DisplayMetrics
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    private var requestedMic = false
    private var pending: MethodChannel.Result? = null
    private val projectionManager get() =
        getSystemService(MediaProjectionManager::class.java)

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "dev.recordlyport/media")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "status" -> result.success(CaptureService.snapshot())
                    "start" -> {
                        if (pending != null || CaptureService.active()) {
                            result.error("busy", "Recording is already active", null)
                            return@setMethodCallHandler
                        }
                        requestedMic = call.argument<Boolean>("microphone") ?: false
                        pending = result
                        if (requestedMic && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 42)
                        } else launchConsent()
                    }
                    "stop" -> {
                        if (!CaptureService.active()) {
                            result.error("idle", "No recording in progress", null)
                        } else {
                            startService(Intent(this, CaptureService::class.java).setAction(CaptureService.STOP))
                            result.success(null)
                        }
                    }
                    "export" -> {
                        val path = call.argument<String>("path")
                        val start = (call.argument<Number>("startMs") ?: 0).toLong()
                        val end = (call.argument<Number>("endMs") ?: 0).toLong()
                        if (path == null) {
                            result.error("bad_input", "Missing source", null)
                            return@setMethodCallHandler
                        }
                        Thread {
                            try {
                                val output = ClipExporter.export(filesDir, path, start, end)
                                runOnUiThread { result.success(output) }
                            } catch (error: Exception) {
                                runOnUiThread { result.error("export_error", error.message, null) }
                            }
                        }.start()
                    }
                    else -> result.notImplemented()
                }
            }
    }

    private fun launchConsent() {
        try {
            // The Android UI explicitly requests the whole screen. Keep the system
            // consent dialog and request a fresh session every time.
            val consent = if (Build.VERSION.SDK_INT >= 34) {
                projectionManager.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
            } else {
                projectionManager.createScreenCaptureIntent()
            }
            startActivityForResult(consent, 43)
        } catch (error: Exception) {
            pending?.error("capture_error", error.message, null)
            pending = null
        }
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (code == 42) {
            if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) launchConsent()
            else { pending?.error("mic_denied", "Microphone permission denied", null); pending = null }
        }
    }

    @Suppress("DEPRECATION")
    private fun fullDisplaySize(): Pair<Int, Int> {
        return if (Build.VERSION.SDK_INT >= 30) {
            val bounds = windowManager.maximumWindowMetrics.bounds
            bounds.width() to bounds.height()
        } else {
            val metrics = DisplayMetrics()
            windowManager.defaultDisplay.getRealMetrics(metrics)
            metrics.widthPixels to metrics.heightPixels
        }
    }

    override fun onActivityResult(request: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(request, resultCode, data)
        if (request != 43) return
        val response = pending
        pending = null
        if (resultCode != Activity.RESULT_OK || data == null) {
            response?.error("capture_denied", "Screen recording was canceled", null)
            return
        }
        try {
            val (width, height) = fullDisplaySize()
            CaptureService.begin()
            startForegroundService(Intent(this, CaptureService::class.java)
                .putExtra("code", resultCode).putExtra("permission", data)
                .putExtra("mic", requestedMic)
                .putExtra("screenWidth", width).putExtra("screenHeight", height))
            response?.success(null)
        } catch (error: Exception) {
            CaptureService.fail(error.message ?: "Unable to start capture")
            response?.error("capture_error", error.message, null)
        }
    }
}
