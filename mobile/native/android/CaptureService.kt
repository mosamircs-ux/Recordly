package dev.recordlyport.recordly_mobile

import android.app.*
import android.content.*
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaRecorder
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.*
import java.io.File
import kotlin.math.roundToInt

class CaptureService : Service() {
    companion object {
        const val STOP = "dev.recordlyport.STOP_CAPTURE"
        @Volatile private var state = "idle"
        @Volatile private var output: String? = null
        @Volatile private var error: String? = null
        @Synchronized fun begin() { state = "starting"; output = null; error = null }
        @Synchronized fun fail(message: String) { state = "failed"; error = message; output = null }
        @Synchronized fun snapshot(): Map<String, String?> = mapOf("state" to state, "path" to output, "error" to error)
        fun active() = state == "starting" || state == "recording" || state == "stopping"
    }
    private var recorder: MediaRecorder? = null
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var file: File? = null
    private var started = false
    private var finishing = false

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        if (intent?.action == STOP) { finishCapture(); return START_NOT_STICKY }
        if (recorder != null) return START_NOT_STICKY
        try {
            val microphone = intent?.getBooleanExtra("mic", false) ?: false
            val manager = getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(NotificationChannel("recording", "Screen recording", NotificationManager.IMPORTANCE_LOW))
            val stop = PendingIntent.getService(this, 1, Intent(this, CaptureService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            val notification = Notification.Builder(this, "recording")
                .setSmallIcon(android.R.drawable.presence_video_online)
                .setContentTitle("BuildFlow Capture is recording")
                .setContentText("Tap Stop to save the screen recording")
                .setOngoing(true)
                .addAction(Notification.Action.Builder(null, "Stop", stop).build())
                .build()
            val types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION or
                (if (microphone) ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE else 0)
            startForeground(1, notification, types)

            @Suppress("DEPRECATION")
            val permission = intent?.getParcelableExtra<Intent>("permission") ?: error("Screen permission missing")
            val code = intent.getIntExtra("code", Activity.RESULT_CANCELED)
            val mediaProjection = getSystemService(MediaProjectionManager::class.java).getMediaProjection(code, permission)
                ?: error("Screen permission invalid")
            projection = mediaProjection
            mediaProjection.registerCallback(object : MediaProjection.Callback() {
                override fun onStop() { finishCapture() }
            }, Handler(Looper.getMainLooper()))
            val metrics = resources.displayMetrics
            val scale = minOf(1.0, 1920.0 / maxOf(metrics.widthPixels, metrics.heightPixels))
            val width = ((metrics.widthPixels * scale).roundToInt() / 2 * 2).coerceAtLeast(2)
            val height = ((metrics.heightPixels * scale).roundToInt() / 2 * 2).coerceAtLeast(2)
            val path = File(filesDir, "capture-${System.currentTimeMillis()}.mp4")
            file = path
            @Suppress("DEPRECATION")
            val r = if (Build.VERSION.SDK_INT >= 31) MediaRecorder(this) else MediaRecorder()
            recorder = r
            if (microphone) r.setAudioSource(MediaRecorder.AudioSource.MIC)
            r.setVideoSource(MediaRecorder.VideoSource.SURFACE)
            r.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            r.setVideoEncoder(MediaRecorder.VideoEncoder.H264)
            if (microphone) {
                r.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
                r.setAudioSamplingRate(44100)
            }
            r.setVideoSize(width, height)
            r.setVideoFrameRate(30)
            r.setVideoEncodingBitRate(5_000_000)
            r.setOutputFile(path.absolutePath)
            r.prepare()
            display = mediaProjection.createVirtualDisplay("BuildFlow Capture", width, height, metrics.densityDpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.surface, null, null)
            r.start()
            started = true
            state = "recording"
        } catch (exception: Exception) {
            fail(exception.message ?: "Capture failed")
            release()
            file?.delete()
            stopSelf()
        }
        return START_NOT_STICKY
    }

    private fun finishCapture() {
        if (finishing) return
        finishing = true
        state = "stopping"
        try {
            check(started) { "No frames captured" }
            recorder?.stop()
            started = false
            val saved = file ?: error("Missing output")
            check(saved.length() > 0) { "Empty recording" }
            output = saved.absolutePath
            state = "completed"
        } catch (exception: Exception) {
            fail(exception.message ?: "Recording too short or interrupted")
            file?.delete()
        } finally {
            release()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun release() {
        finishing = true
        runCatching { display?.release() }
        display = null
        runCatching { recorder?.release() }
        recorder = null
        runCatching { projection?.stop() }
        projection = null
    }

    override fun onDestroy() {
        if (started && !finishing) finishCapture() else release()
        super.onDestroy()
    }
}
