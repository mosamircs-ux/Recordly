package dev.recordlyport.recordly_mobile

import android.media.*
import java.io.File
import java.nio.ByteBuffer

object ClipExporter {
    // Stream-copy avoids lossy re-encoding. Trim start is aligned to the
    // preceding video keyframe; exact frame cuts need a transcoding pipeline.
    fun export(directory: File, path: String, startMs: Long, endMs: Long): String {
        require(startMs >= 0 && endMs > startMs) { "Invalid trim range" }
        val src = File(path)
        require(src.isFile) { "Source file is not available" }
        val target = File(directory, "export-${System.currentTimeMillis()}.mp4")
        val extractor = MediaExtractor()
        var muxer: MediaMuxer? = null
        var success = false
        try {
            extractor.setDataSource(path)
            val m = MediaMuxer(target.absolutePath, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            muxer = m
            val tracks = mutableMapOf<Int, Int>()
            var video = -1
            for (index in 0 until extractor.trackCount) {
                val format = extractor.getTrackFormat(index)
                val mime = format.getString(MediaFormat.KEY_MIME) ?: continue
                if (mime.startsWith("video/") || mime.startsWith("audio/")) {
                    tracks[index] = m.addTrack(format)
                    if (mime.startsWith("video/")) {
                        video = index
                        if (format.containsKey(MediaFormat.KEY_ROTATION)) {
                            m.setOrientationHint(format.getInteger(MediaFormat.KEY_ROTATION))
                        }
                    }
                }
            }
            require(video >= 0) { "No video track" }
            extractor.selectTrack(video)
            extractor.seekTo(startMs * 1000, MediaExtractor.SEEK_TO_PREVIOUS_SYNC)
            val base = extractor.sampleTime.coerceAtLeast(0L)
            require(base < endMs * 1000) { "No samples in trim range" }
            extractor.unselectTrack(video)
            tracks.keys.forEach { extractor.selectTrack(it) }
            extractor.seekTo(base, MediaExtractor.SEEK_TO_PREVIOUS_SYNC)
            m.start()
            val buffer = ByteBuffer.allocate(32 * 1024 * 1024)
            val info = MediaCodec.BufferInfo()
            val lastTimestamp = mutableMapOf<Int, Long>()
            while (extractor.sampleTrackIndex >= 0) {
                val time = extractor.sampleTime
                if (time >= endMs * 1000) break
                val index = extractor.sampleTrackIndex
                if (time >= base && tracks.containsKey(index)) {
                    buffer.clear()
                    val size = extractor.readSampleData(buffer, 0)
                    if (size < 0) break
                    val timestamp = time - base
                    if (timestamp > (lastTimestamp[index] ?: -1L)) {
                        info.set(0, size, timestamp,
                            if (extractor.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC != 0) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
                        m.writeSampleData(tracks.getValue(index), buffer, info)
                        lastTimestamp[index] = timestamp
                    }
                }
                extractor.advance()
            }
            require(lastTimestamp.containsKey(video)) { "No video samples exported" }
            m.stop()
            success = true
            return target.absolutePath
        } finally {
            runCatching { extractor.release() }
            runCatching { muxer?.release() }
            if (!success) target.delete()
        }
    }
}
