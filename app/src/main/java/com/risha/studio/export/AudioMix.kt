package com.risha.studio.export

import android.content.Context
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaPlayer
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** مقطع صوت مثل ما يحفظه المحرك. */
data class AudioClip(val id: Long, val asset: Long, val name: String, val start: Float, val volume: Float, val trim: Float, val muted: Boolean) {
    fun toJson(): JSONObject = JSONObject().put("id", id).put("asset", asset).put("name", name).put("start", start.toDouble())
        .put("volume", volume.toDouble()).put("trim", trim.toDouble()).put("muted", muted)
}

/**
 * الصوت بالمشروع: إضافة ملف (يتخزن داخل ‎.risha‎)، فك أي صيغة يدعمها أندرويد (mp3/m4a/aac/wav/ogg/flac)،
 * خلط المقاطع على الخط الزمني، وتشغيلها ويا المعاينة.
 */
object AudioMix {
    const val RATE = 44100

    fun clips(p: Project): List<AudioClip> {
        val a = p.query("audio", JSONObject()) as? JSONArray ?: return emptyList()
        return (0 until a.length()).map { a.getJSONObject(it) }.map {
            AudioClip(it.getLong("id"), it.getLong("asset"), it.optString("name"), it.optDouble("start").toFloat(), it.optDouble("volume", 1.0).toFloat(),
                it.optDouble("trim", 0.0).toFloat(), it.optBoolean("muted"))
        }
    }

    fun add(p: Project, name: String, mime: String, bytes: ByteArray, startFrame: Float): Long {
        val asset = Native.nAddAsset(p.nativeHandle, name, mime.ifBlank { "audio/*" }, 1, 1, bytes)
        val id = p.call("add_audio", JSONObject().put("asset", asset).put("name", name).put("start", startFrame.toDouble()))
        p.refresh()
        return (id as? Number)?.toLong() ?: 0L
    }

    fun set(p: Project, clips: List<AudioClip>) {
        p.call("set_audio", JSONObject().put("clips", JSONArray(clips.map { it.toJson() })))
    }

    private fun tempFile(ctx: Context, p: Project, asset: Long): File {
        val f = File(ctx.cacheDir, "audio_${System.identityHashCode(p)}_$asset")
        if (!f.exists() || f.length() == 0L) f.writeBytes(Native.nAsset(p.nativeHandle, asset))
        return f
    }

    /** يبدل صوت المقطع بنسخة منظفة. الأصلي يبقى بالمشروع، و«تراجع» يرجعه. */
    fun denoise(ctx: Context, p: Project, c: AudioClip) {
        val pcm = Denoise.clean(decode(tempFile(ctx, p, c.asset)))
        val asset = Native.nAddAsset(p.nativeHandle, "${c.name} (منظف)", "audio/wav", 1, 1, Denoise.wav(pcm, RATE))
        set(p, clips(p).map { if (it.id == c.id) it.copy(asset = asset) else it })
        p.refresh()
    }

    /** يفك ملف صوت إلى PCM أحادي 16-بت بمعدل RATE. */
    fun decode(file: File): ShortArray = decode({ it.setDataSource(file.absolutePath) })

    /** جزء من صوت ملف أو فيديو (بالثواني)، مضبوط من أول لحظة مطلوبة. */
    fun decodePart(ctx: Context, uri: android.net.Uri, from: Float, to: Float): ShortArray = decode({ it.setDataSource(ctx, uri, null) }, from, to)

    private fun decode(open: (MediaExtractor) -> Unit, from: Float = 0f, to: Float = Float.MAX_VALUE): ShortArray {
        val ex = MediaExtractor()
        try { open(ex) } catch (e: Exception) { ex.release(); throw e }
        val ti = (0 until ex.trackCount).firstOrNull { ex.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true }
            ?: run { ex.release(); throw IllegalArgumentException("الملف ما بيه صوت") }
        ex.selectTrack(ti)
        val fmt = ex.getTrackFormat(ti)
        val codec = MediaCodec.createDecoderByType(fmt.getString(MediaFormat.KEY_MIME)!!)
        codec.configure(fmt, null, null, 0); codec.start()
        var rate = fmt.getInteger(MediaFormat.KEY_SAMPLE_RATE)
        var ch = fmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
        val out = java.io.ByteArrayOutputStream()
        if (from > 0f) ex.seekTo((from * 1e6).toLong(), MediaExtractor.SEEK_TO_PREVIOUS_SYNC)
        val endUs = if (to < 1e6f) (to * 1e6).toLong() else Long.MAX_VALUE; var first = -1L
        val info = MediaCodec.BufferInfo()
        var inEos = false
        try {
            while (true) {
                if (!inEos) {
                    val i = codec.dequeueInputBuffer(10_000)
                    if (i >= 0) {
                        val n = ex.readSampleData(codec.getInputBuffer(i)!!, 0)
                        if (n < 0 || ex.sampleTime > endUs) { codec.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); inEos = true }
                        else { codec.queueInputBuffer(i, 0, n, ex.sampleTime, 0); ex.advance() }
                    }
                }
                val o = codec.dequeueOutputBuffer(info, 10_000)
                if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    codec.outputFormat.let { rate = it.getInteger(MediaFormat.KEY_SAMPLE_RATE); ch = it.getInteger(MediaFormat.KEY_CHANNEL_COUNT) }
                } else if (o >= 0) {
                    val b = codec.getOutputBuffer(o)!!
                    if (first < 0 && info.size > 0) first = info.presentationTimeUs
                    val bytes = ByteArray(info.size); b.position(info.offset); b.get(bytes)
                    out.write(bytes)
                    codec.releaseOutputBuffer(o, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                }
                if (out.size() > 200 * 1024 * 1024) break
            }
        } finally { codec.stop(); codec.release(); ex.release() }
        val raw = out.toByteArray()
        val n = raw.size / 2 / ch.coerceAtLeast(1)
        val mono = FloatArray(n) { i -> var s = 0f; for (c in 0 until ch) { val k = (i * ch + c) * 2; s += ((raw[k].toInt() and 0xFF) or (raw[k + 1].toInt() shl 8)).toShort().toFloat() }; s / ch }
        val pcm = resample(mono, rate, RATE)
        return if (to < 1e6f) cut(pcm, first.coerceAtLeast(0) / 1e6f, from, to) else pcm
    }

    /** الصوت المفكوك يبدي من [first] ثانية: ناخذ [from]..[to]، والناقص بالبداية سكوت حتى تبقى المزامنة. */
    fun cut(pcm: ShortArray, first: Float, from: Float, to: Float): ShortArray {
        val n = ((to - from) * RATE).toInt().coerceAtLeast(0); val skip = ((from - first) * RATE).toInt()
        val end = (pcm.size - skip).coerceIn(0, n)
        return ShortArray(end) { i -> pcm.getOrElse(i + skip) { 0 } }
    }

    fun resample(x: FloatArray, from: Int, to: Int): ShortArray {
        if (from == to) return ShortArray(x.size) { x[it].toInt().coerceIn(-32768, 32767).toShort() }
        val n = (x.size.toLong() * to / from).toInt()
        return ShortArray(n) { i ->
            val t = i.toDouble() * from / to; val a = t.toInt(); val f = (t - a).toFloat()
            val v = x.getOrElse(a) { 0f } * (1 - f) + x.getOrElse(a + 1) { 0f } * f
            v.toInt().coerceIn(-32768, 32767).toShort()
        }
    }

    /** يخلط المقاطع بطول المشروع (مقطوعة على نهايته). */
    fun mixClips(decoded: List<Pair<AudioClip, ShortArray>>, frames: Int, fps: Int): ShortArray {
        val total = (frames.toLong() * RATE / fps).toInt()
        val acc = FloatArray(total)
        for ((c, pcm) in decoded) {
            if (c.muted || c.volume <= 0f) continue
            val off = (c.start / fps * RATE).toInt()
            val skip = (c.trim * RATE).toInt()
            for (i in skip until pcm.size) {
                val j = off + i - skip
                if (j >= total) break
                if (j >= 0) acc[j] += pcm[i] * c.volume
            }
        }
        return ShortArray(total) { acc[it].toInt().coerceIn(-32768, 32767).toShort() }
    }

    fun mix(ctx: Context, p: Project): ShortArray? {
        val cs = clips(p).filter { !it.muted }
        if (cs.isEmpty()) return null
        val s = p.summary
        val cache = HashMap<Long, ShortArray>()
        val dec = cs.mapNotNull { c -> runCatching { c to cache.getOrPut(c.asset) { decode(tempFile(ctx, p, c.asset)) } }.getOrNull() }
        return if (dec.isEmpty()) null else mixClips(dec, s.frames, s.fps)
    }

    /** علو الصوت لكل إطار (0..1، مطبّع على أعلى قيمة) لمقطع واحد بمكانه بالخط الزمني. */
    fun envelope(pcm: ShortArray, fps: Int, trim: Float): FloatArray {
        val per = (RATE / fps.coerceAtLeast(1)).coerceAtLeast(1)
        val skip = (trim * RATE).toInt().coerceAtLeast(0)
        val n = ((pcm.size - skip) / per).coerceAtLeast(0)
        val e = FloatArray(n) { f ->
            var acc = 0.0; val a = skip + f * per
            for (i in a until minOf(a + per, pcm.size)) { val v = pcm[i] / 32768.0; acc += v * v }
            kotlin.math.sqrt(acc / per).toFloat()
        }
        val mx = e.maxOrNull()?.takeIf { it > 1e-6 } ?: return e
        for (i in e.indices) e[i] = (e[i] / mx).coerceIn(0f, 1f)
        return e
    }

    /** حدّة الصوت لكل إطار: تقاطعات الصفر بالثانية ÷ ١٠٠٠٠ (السين عالية، الواو واطية). */
    fun brightness(pcm: ShortArray, fps: Int, trim: Float): FloatArray {
        val per = (RATE / fps.coerceAtLeast(1)).coerceAtLeast(1)
        val skip = (trim * RATE).toInt().coerceAtLeast(0)
        return FloatArray(((pcm.size - skip) / per).coerceAtLeast(0)) { f ->
            var n = 0; val a = skip + f * per
            for (i in a + 1 until minOf(a + per, pcm.size)) if ((pcm[i] >= 0) != (pcm[i - 1] >= 0)) n++
            (n * (RATE.toFloat() / per) / 10000f).coerceIn(0f, 1f)
        }
    }

    /** يحلل التسجيل ويبدّل رسومات الفم (طبقات التبديل أو أقراص الكلام) وياه. يرجّع عدد المفاتيح. */
    fun lipsyncMouths(ctx: Context, p: Project, c: AudioClip): Int {
        val pcm = decode(tempFile(ctx, p, c.asset)); val fps = p.summary.fps
        val a = JSONObject().put("start", c.start.toDouble()).put("blink", true)
            .put("amps", JSONArray(envelope(pcm, fps, c.trim).map { it.toDouble() }))
            .put("bright", JSONArray(brightness(pcm, fps, c.trim).map { it.toDouble() }))
        return (p.call("speak", a) as JSONObject).getInt("keys")
    }

    fun clipEnvelope(ctx: Context, p: Project, c: AudioClip): FloatArray =
        envelope(decode(tempFile(ctx, p, c.asset)), p.summary.fps, c.trim)

    /** مزامنة الفم من مقطع صوت: على العظمة المختارة (يتمدد عمودياً) أو على طبقة صورة بيها أشكال فم. */
    fun lipsync(ctx: Context, p: Project, c: AudioClip, bone: Long?, layer: Long?): Int {
        val env = clipEnvelope(ctx, p, c)
        val a = JSONObject().put("amps", JSONArray(env.map { it.toDouble() })).put("start", c.start.toDouble())
        if (bone != null) a.put("bone", bone) else a.put("layer", layer)
        return (p.call("lipsync", a) as Number).toInt()
    }

    /** تشغيل المعاينة: كل مقطع بمشغّل، يبدي من مكانه حسب الإطار الحالي. */
    class Preview(private val ctx: Context, private val p: Project) {
        private val players = ArrayList<Pair<AudioClip, MediaPlayer>>()
        fun play(frame: Float) {
            stop()
            val fps = p.summary.fps.toFloat()
            for (c in clips(p)) {
                if (c.muted) continue
                val atSec = (frame - c.start) / fps + c.trim
                runCatching {
                    val mp = MediaPlayer().apply { setDataSource(tempFile(ctx, p, c.asset).absolutePath); prepare(); setVolume(c.volume.coerceAtMost(1f), c.volume.coerceAtMost(1f)) }
                    if (atSec >= 0) { mp.seekTo((atSec * 1000).toInt()); mp.start() }
                    else android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ runCatching { mp.seekTo((c.trim * 1000).toInt()); mp.start() } }, (-atSec * 1000).toLong())
                    players += c to mp
                }
            }
        }
        fun stop() { players.forEach { runCatching { it.second.stop(); it.second.release() } }; players.clear() }
    }
}
