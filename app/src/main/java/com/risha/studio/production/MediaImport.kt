package com.risha.studio.production

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.OpenableColumns
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioMix
import com.risha.studio.export.Denoise
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.ceil
import kotlin.math.sqrt

/** فيديو مستورد: أطلس صورة واحد بيه الإطارات، ومتى يبين كل مربع. */
class VideoAtlas(val bitmap: Bitmap, val regions: List<FloatArray>, val keys: List<Pair<Int, Int>>, val seconds: Float, val cut: Boolean)

object MediaImport {
    private const val ATLAS = 4096
    private const val VIDEO_FPS = 12
    private const val MAX_SECONDS = 20f

    fun name(ctx: Context, uri: Uri): String = runCatching {
        ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    }.getOrNull()?.substringBeforeLast('.')?.take(40) ?: "ملف"

    fun bytes(ctx: Context, uri: Uri, max: Int = 40 * 1024 * 1024): ByteArray {
        val input = ctx.contentResolver.openInputStream(uri) ?: throw IllegalArgumentException("ما كدرت أفتح الملف")
        return input.use { s ->
            val out = java.io.ByteArrayOutputStream(); val buf = ByteArray(64 * 1024)
            while (true) { val n = s.read(buf); if (n < 0) break; out.write(buf, 0, n); require(out.size() <= max) { "الملف أكبر من ${max / 1024 / 1024} ميغا" } }
            out.toByteArray()
        }
    }

    fun image(ctx: Context, uri: Uri): Bitmap {
        val data = bytes(ctx, uri)
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(data, 0, data.size, o)
        var sample = 1; while (maxOf(o.outWidth, o.outHeight) / sample > 4096) sample *= 2
        return BitmapFactory.decodeByteArray(data, 0, data.size, BitmapFactory.Options().apply { inSampleSize = sample }) ?: throw IllegalArgumentException("الملف مو صورة")
    }

    /** حجم المربع وعدد الأعمدة حتى [count] إطار بنسبة [aspect] تلم بأطلس واحد. */
    fun cell(count: Int, aspect: Float): Triple<Int, Int, Int> {
        var h = sqrt(ATLAS.toFloat() * ATLAS / (count.coerceAtLeast(1) * aspect)).toInt().coerceAtMost(720)
        while (h > 16) {
            val w = (h * aspect).toInt().coerceAtLeast(16)
            val cols = ATLAS / w
            if (cols > 0 && ceil(count / cols.toFloat()).toInt() * h <= ATLAS) return Triple(w, h, cols)
            h -= 2
        }
        throw IllegalArgumentException("الفيديو طويل كلش")
    }

    /** يقرأ الفيديو بـ١٢ إطار بالثانية (أول ٢٠ ثانية). [start] إطار المشروع الي يبدي منه. */
    fun video(ctx: Context, uri: Uri, fps: Int, start: Int, progress: (Float) -> Unit = {}): VideoAtlas {
        val r = MediaMetadataRetriever()
        try {
            r.setDataSource(ctx, uri)
            val full = (r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L) / 1000f
            val seconds = minOf(full, MAX_SECONDS)
            require(seconds > 0f) { "ما كدرت أقرا الفيديو" }
            val count = (seconds * VIDEO_FPS).toInt().coerceAtLeast(1)
            val first = r.getFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST) ?: throw IllegalArgumentException("ما كدرت أقرا الفيديو")
            val (w, h, cols) = cell(count, first.width.toFloat() / first.height)
            val sheet = Bitmap.createBitmap(cols * w, ceil(count / cols.toFloat()).toInt() * h, Bitmap.Config.ARGB_8888)
            val canvas = android.graphics.Canvas(sheet)
            val regions = ArrayList<FloatArray>(); val keys = ArrayList<Pair<Int, Int>>()
            val paint = android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)
            var last = first
            for (i in 0 until count) {
                val b = r.getFrameAtTime(i * 1_000_000L / VIDEO_FPS, MediaMetadataRetriever.OPTION_CLOSEST) ?: last
                val x = (i % cols) * w; val y = (i / cols) * h
                canvas.drawBitmap(b, null, android.graphics.Rect(x, y, x + w, y + h), paint)
                regions += floatArrayOf(x.toFloat(), y.toFloat(), w.toFloat(), h.toFloat())
                keys += (start + i * fps / VIDEO_FPS) to i
                last = b
                progress((i + 1f) / count)
            }
            return VideoAtlas(sheet, regions, keys, seconds, full > MAX_SECONDS)
        } finally { r.release() }
    }

    /** يحط الفيديو بالمشروع: طبقة خلفية تتحرك، وصوته مقطع على الخط الزمني. */
    fun addVideo(p: com.risha.studio.engine.Project, v: VideoAtlas, name: String, sound: ShortArray?, start: Int) {
        val asset = p.addImageAsset(name, v.bitmap)
        p.begin()
        try {
            val id = (p.call("add_image_layer", obj("asset" to asset, "name" to name, "index" to 0)) as JSONObject).getLong("id")
            p.call("video_frames", obj("layer" to id, "regions" to JSONArray(v.regions.map { JSONArray(it.map { x -> x.toDouble() }) }),
                "keys" to JSONArray(v.keys.map { JSONArray(listOf(it.first, it.second)) })))
            val end = start + ceil(v.seconds * p.summary.fps).toInt()
            if (end > p.summary.frames) p.exec(cmd("set_doc", "frames" to end))
            if (sound != null && sound.isNotEmpty()) AudioMix.add(p, "$name (صوت)", "audio/wav", Denoise.wav(sound, AudioMix.RATE), start.toFloat())
            p.commit()
        } catch (e: Exception) { p.rollback(); throw e }
    }
}
