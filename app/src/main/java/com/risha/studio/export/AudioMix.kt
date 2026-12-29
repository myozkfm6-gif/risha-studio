package com.risha.studio.export

import android.content.Context
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** مقطع صوت مثل ما يحفظه المحرك. */
data class AudioClip(val id: Long, val asset: Long, val name: String, val start: Float, val volume: Float, val trim: Float, val muted: Boolean,
    /** طول المسموع بثواني الملف (0 = لآخره). */
    val len: Float = 0f, val fadeIn: Float = 0f, val fadeOut: Float = 0f, val speed: Float = 1f,
    /** الشخصية صاحبة الصوت، ودوره: voice / music / sfx. */
    val owner: String = "", val role: String = "") {
    fun toJson(): JSONObject = JSONObject().put("id", id).put("asset", asset).put("name", name).put("start", start.toDouble())
        .put("volume", volume.toDouble()).put("trim", trim.toDouble()).put("muted", muted).put("len", len.toDouble())
        .put("fade_in", fadeIn.toDouble()).put("fade_out", fadeOut.toDouble()).put("speed", speed.toDouble()).put("owner", owner).put("role", role)

    /** ثواني الملف الي تنسمع من هالمقطع (file = طول الملف كله). */
    fun source(file: Float): Float { val rest = (file - trim).coerceAtLeast(0f); return if (len > 0f) minOf(len, rest) else rest }
    /** طوله على الخط الزمني بالإطارات. */
    fun frames(file: Float, fps: Int): Float = source(file) / speed.coerceIn(0.25f, 4f) * fps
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
                it.optDouble("trim", 0.0).toFloat(), it.optBoolean("muted"), it.optDouble("len", 0.0).toFloat(), it.optDouble("fade_in", 0.0).toFloat(),
                it.optDouble("fade_out", 0.0).toFloat(), it.optDouble("speed", 1.0).toFloat(), it.optString("owner"), it.optString("role"))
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
    fun decode(file: File): ShortArray = wavPcm(file.readBytes()) ?: decode({ it.setDataSource(file.absolutePath) })

    /** ملف WAV ‏16-بت ينقري مباشرة (تسجيلات ريشة المنظفة وصوت الفيديو المستورد)؛ غيره يرجع null. */
    fun wavPcm(b: ByteArray): ShortArray? {
        if (b.size < 44 || String(b, 0, 4) != "RIFF" || String(b, 8, 4) != "WAVE") return null
        val bb = java.nio.ByteBuffer.wrap(b).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        var at = 12; var ch = 0; var rate = 0; var bits = 0; var fmt = 0
        while (at + 8 <= b.size) {
            val id = String(b, at, 4); val size = bb.getInt(at + 4); val body = at + 8
            if (size < 0) return null
            if (id == "fmt " && body + 16 <= b.size) { fmt = bb.getShort(body).toInt(); ch = bb.getShort(body + 2).toInt(); rate = bb.getInt(body + 4); bits = bb.getShort(body + 14).toInt() }
            if (id == "data") {
                if (fmt != 1 || bits != 16 || ch < 1 || rate < 1000) return null
                val n = minOf(size, b.size - body) / 2 / ch
                val mono = FloatArray(n) { i -> var s = 0f; for (c in 0 until ch) s += bb.getShort(body + (i * ch + c) * 2); s / ch }
                return resample(mono, rate, RATE)
            }
            at = body + size + (size and 1)
        }
        return null
    }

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

    /** يسرّع أو يبطّئ بدون ما تتغير طبقة الصوت (تركيب نوافذ متداخلة بأقرب تطابق). */
    fun stretch(x: ShortArray, speed: Float): ShortArray {
        if (speed == 1f || x.size < 4096) return if (speed == 1f) x else resample(FloatArray(x.size) { x[it].toFloat() }, (RATE * speed).toInt(), RATE)
        val win = 1024; val hop = win / 2; val seek = 384
        val n = (x.size / speed).toInt()
        val out = FloatArray(n + win); val weight = FloatArray(n + win)
        val w = FloatArray(win) { (0.5 - 0.5 * kotlin.math.cos(2 * Math.PI * it / win)).toFloat() + 1e-3f }
        var prev = 0; var o = 0
        while (o < n) {
            val want = (o * speed).toInt()
            var best = want.coerceIn(0, x.size - 1)
            if (o > 0) {
                val tail = prev + hop
                var score = Float.NEGATIVE_INFINITY
                var k = (want - seek).coerceAtLeast(0)
                val end = minOf(want + seek, x.size - hop)
                while (k <= end) {
                    var c = 0f; var e = 1f; var i = 0
                    while (i < hop && tail + i < x.size) { val v = x[k + i].toFloat(); c += v * x[tail + i]; e += v * v; i += 4 }
                    val q = c / kotlin.math.sqrt(e)
                    if (q > score) { score = q; best = k }
                    k += 4
                }
            }
            for (i in 0 until win) { val j = best + i; if (j >= x.size) break; out[o + i] += x[j] * w[i]; weight[o + i] += w[i] }
            prev = best; o += hop
        }
        return ShortArray(n) { (out[it] / weight[it].coerceAtLeast(1e-3f)).toInt().coerceIn(-32768, 32767).toShort() }
    }

    /** صوت المقطع نفسه بعد القص والسرعة والمستوى والتلاشي. */
    fun render(c: AudioClip, pcm: ShortArray): FloatArray {
        val skip = (c.trim * RATE).toInt().coerceIn(0, pcm.size)
        val end = if (c.len > 0f) minOf(pcm.size, skip + (c.len * RATE).toInt()) else pcm.size
        val part = if (skip == 0 && end == pcm.size) pcm else pcm.copyOfRange(skip, end.coerceAtLeast(skip))
        val s = stretch(part, c.speed.coerceIn(0.25f, 4f))
        val fi = (c.fadeIn * RATE).toInt(); val fo = (c.fadeOut * RATE).toInt()
        return FloatArray(s.size) { i ->
            var g = c.volume
            if (i < fi) g *= i.toFloat() / fi
            if (fo > 0 && i >= s.size - fo) g *= (s.size - i).toFloat() / fo
            s[i] * g
        }
    }

    /** يخلط المقاطع بطول المشروع (مقطوعة على نهايته). [duck]: الموسيقى تنخفض وقت الكلام. */
    fun mixClips(decoded: List<Pair<AudioClip, ShortArray>>, frames: Int, fps: Int, duck: Boolean = true): ShortArray {
        val total = (frames.toLong() * RATE / fps).toInt()
        val acc = FloatArray(total); val music = FloatArray(total); val talk = FloatArray(total)
        var hasMusic = false; var hasTalk = false
        for ((c, pcm) in decoded) {
            if (c.muted || c.volume <= 0f) continue
            val off = (c.start / fps * RATE).toInt()
            val x = render(c, pcm)
            val bed = c.role == "music"; val voice = c.role == "voice"
            val into = if (bed) music else acc
            for (i in x.indices) {
                val j = off + i
                if (j >= total) break
                if (j < 0) continue
                into[j] += x[i]
                if (voice) talk[j] = maxOf(talk[j], kotlin.math.abs(x[i]))
            }
            hasMusic = hasMusic || bed; hasTalk = hasTalk || voice
        }
        if (hasMusic) {
            if (duck && hasTalk) {
                // ينزل خلال ٠٫١ ثانية من يبدي الكلام ويرجع خلال ٠٫٥ ثانية بعده
                val block = RATE / 100; var g = 1f; var hold = 0
                var at = 0
                while (at < total) {
                    val end = minOf(at + block, total)
                    var peak = 0f
                    for (i in at until minOf(end + block * 10, total)) if (talk[i] > peak) peak = talk[i]
                    if (peak > 700f) hold = 30 else if (hold > 0) hold--
                    val goal = if (hold > 0) 0.28f else 1f
                    val next = if (goal < g) maxOf(goal, g - 0.08f) else minOf(goal, g + 0.015f)
                    for (i in at until end) acc[i] += music[i] * (g + (next - g) * (i - at) / block)
                    g = next; at = end
                }
            } else for (i in 0 until total) acc[i] += music[i]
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

    /** صوت المقطع مثل ما ينسمع (بعد القص والسرعة)، بلا مستوى ولا تلاشي: لمزامنة الفم ورسم الموجة. */
    fun heard(c: AudioClip, pcm: ShortArray): ShortArray {
        val x = render(c.copy(volume = 1f, fadeIn = 0f, fadeOut = 0f), pcm)
        return ShortArray(x.size) { x[it].toInt().coerceIn(-32768, 32767).toShort() }
    }

    /** الملف المفكوك كامل (للخط الزمني). */
    fun pcm(ctx: Context, p: Project, asset: Long): ShortArray = decode(tempFile(ctx, p, asset))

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
    fun lipsyncMouths(ctx: Context, p: Project, c: AudioClip, who: String? = null): Int {
        val pcm = heard(c, decode(tempFile(ctx, p, c.asset))); val fps = p.summary.fps
        val a = JSONObject().put("start", c.start.toDouble()).put("blink", true)
            .put("amps", JSONArray(envelope(pcm, fps, 0f).map { it.toDouble() }))
            .put("bright", JSONArray(brightness(pcm, fps, 0f).map { it.toDouble() }))
        if (who != null) a.put("who", who)
        return (p.call("speak", a) as JSONObject).getInt("keys")
    }

    fun clipEnvelope(ctx: Context, p: Project, c: AudioClip): FloatArray =
        envelope(heard(c, decode(tempFile(ctx, p, c.asset))), p.summary.fps, 0f)

    /** مزامنة الفم من مقطع صوت: على العظمة المختارة (يتمدد عمودياً) أو على طبقة صورة بيها أشكال فم. */
    fun lipsync(ctx: Context, p: Project, c: AudioClip, bone: Long?, layer: Long?): Int {
        val env = clipEnvelope(ctx, p, c)
        val a = JSONObject().put("amps", JSONArray(env.map { it.toDouble() })).put("start", c.start.toDouble())
        if (bone != null) a.put("bone", bone) else a.put("layer", layer)
        return (p.call("lipsync", a) as Number).toInt()
    }

    /**
     * المعاينة: نفس خلط التصدير بالضبط يشتغل من AudioTrack، وموضع التشغيل هو ساعة الإطارات،
     * فما يصير تأخير ولا فرق سرعة بين الي تشوفه والي تسمعه والي تصدّره.
     */
    class Preview(private val ctx: Context, private val p: Project) {
        private var track: AudioTrack? = null
        private var key: String = ""
        private var pcm: ShortArray? = null
        private var from = 0

        private fun stamp(): String = p.summary.let { "${it.frames}/${it.fps}/" + clips(p).joinToString(";") { c -> c.toString() } }

        /** يجهّز الخلط (ممكن ياخذ وقت: يتنادى بخيط خلفي). */
        @Synchronized fun prepare(): Boolean {
            val k = stamp()
            if (k != key) { pcm = runCatching { mix(ctx, p) }.getOrNull(); key = k }
            return pcm != null
        }

        /** يرجع true إذا الصوت اشتغل وصار يكدر يكون الساعة. */
        fun play(frame: Float): Boolean {
            stop()
            if (!prepare()) return false
            val x = pcm ?: return false
            from = (frame / p.summary.fps.coerceAtLeast(1) * RATE).toInt()
            if (from < 0 || from >= x.size) return false
            return runCatching {
                val t = AudioTrack.Builder()
                    .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                    .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                    .setTransferMode(AudioTrack.MODE_STATIC).setBufferSizeInBytes((x.size - from) * 2).build()
                t.write(x, from, x.size - from)
                t.play(); track = t
                true
            }.getOrDefault(false)
        }

        /** ثواني المشروع الي دا تنسمع هسه، أو null إذا الصوت مو شغال أو بعده ما بدا. */
        fun seconds(): Float? {
            val t = track ?: return null
            val head = runCatching { t.playbackHeadPosition }.getOrDefault(0)
            return if (head <= 0) null else (from + head).toFloat() / RATE
        }

        fun stop() { track?.let { runCatching { it.pause(); it.flush(); it.release() } }; track = null }
    }
}
