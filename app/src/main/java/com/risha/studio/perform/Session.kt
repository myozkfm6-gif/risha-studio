package com.risha.studio.perform

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioMix
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.max
import kotlin.math.min

/**
 * جلسة أداء: القراءات (وجه، جسم، صوت) تدخل من خيط الكاميرا أو المايك، المحرك يحرك الشخصية،
 * وخيط ثاني يرسمها. الشاشة ما تشتغل بيها إلا عرض الصورة الجاهزة، فحتى الجهاز الضعيف ما يعلگ.
 * المشروع ما يتغير إلا من ينكتب التسجيل.
 */
class PerformSession(val project: Project, val from: Int, private val who: String?, private val body: Boolean, private val only: List<String>?) {
    enum class Zoom(val label: String) { Face("الوجه"), Half("النص"), Full("كلها") }

    var parts by mutableStateOf<List<String>>(emptyList()); private set
    var stage by mutableStateOf<Bitmap?>(null); private set
    var zoom by mutableStateOf(Zoom.Half)
    /** أداء هاللحظة (للمؤشرات على الشاشة). */
    var act by mutableStateOf<JSONObject?>(null); private set
    var fps by mutableFloatStateOf(0f); private set
    @Volatile var recording = false; private set
    private var bounds: FloatArray? = null
    private var head: FloatArray? = null
    private val samples = ArrayList<JSONObject>()
    private var t0 = 0f
    private val born = SystemClock.elapsedRealtimeNanos()
    fun now() = (SystemClock.elapsedRealtimeNanos() - born) / 1e9f

    private var neutral: JSONObject? = null
    private var steady = 0
    @Volatile private var askNeutral = false
    /** صارت المعايرة على وجهك. */
    var calibrated by mutableStateOf(false); private set

    private val ui = Handler(Looper.getMainLooper())
    private val lock = Object()
    private var dirty = false
    @Volatile private var closed = false
    @Volatile private var w = 0
    @Volatile private var h = 0
    @Volatile private var shownFrame = from
    private var pen: Thread? = null

    fun start() {
        val a = obj("frame" to from, "body" to body)
        if (who != null) a.put("who", who)
        if (only != null) a.put("only", JSONArray(only))
        val r = project.query("perform_start", a) as JSONObject
        fun box(k: String) = r.optJSONArray(k)?.let { b -> FloatArray(4) { i -> b.getDouble(i).toFloat() } }
        bounds = box("bounds"); head = box("head")
        parts = r.getJSONArray("parts").let { p -> (0 until p.length()).map(p::getString) }
        if (parts == listOf("mouth")) zoom = Zoom.Face
        pen = Thread({ draw() }, "risha-perform").apply { isDaemon = true; start() }
        kick()
    }

    /** يعاير على وجهك هسه (باوع گدامك وأنت مرتاح). */
    fun calibrate() { askNeutral = true; steady = 0; calibrated = false }

    private fun legsSeen(raw: JSONObject): Boolean {
        val p = raw.optJSONArray("pose") ?: return false
        return p.length() > 28 && intArrayOf(11, 12, 23, 24, 25, 26, 27, 28).all { p.getJSONArray(it).getDouble(2) > 0.5 }
    }

    private var lastFeed = 0f
    /** المبالغة الكرتونية: 1 مثلك بالضبط، 2 دبل. */
    var gain by mutableFloatStateOf(1f)
    // العرض بين قراءة وقراءة: وقت آخر قراءة، والمسافة بيناتهن (بالمللي). الكاميرا البطيئة ما تبين تقطيع
    @Volatile private var fedAt = 0L
    @Volatile private var every = 0f
    /** قراءة وحدة من الكاميرا أو المايك. من خيط واحد بس. */
    fun feed(raw: JSONObject) {
        if (closed) return
        // بعيد ومبيّن كلك: الوجه صغير وما ينقري، فالوقفة تكفي للمعايرة
        val face = raw.has("shapes") || body && legsSeen(raw)
        if (face && !calibrated) {
            // عشر قراءات متتالية والوجه مبيّن = نثبت وجه الراحة
            if (++steady >= 10) { neutral = JSONObject(raw.toString()); raw.put("neutral", true); askNeutral = false; ui.post { calibrated = true } }
        } else if (!face) steady = 0
        val t = raw.getDouble("t").toFloat()
        val rec = recording
        val fr = if (rec) from + ((t - t0) * project.summary.fps).toInt() else from
        shownFrame = min(fr, project.summary.frames - 1).coerceAtLeast(0)
        raw.put("frame", shownFrame)
        raw.put("gain", gain.toDouble()).put("glide", every > 42f)
        val r = runCatching { project.query("perform_frame", raw) as? JSONObject }.getOrNull()
        if (rec) synchronized(samples) { if (recording) samples.add(JSONObject(raw.toString()).apply { remove("neutral"); remove("frame"); remove("glide"); remove("gain") }) }
        val gap = t - lastFeed; lastFeed = t
        if (gap in 0.001f..0.5f) every += (gap * 1000f - every) * (if (every == 0f) 1f else 0.2f)
        fedAt = SystemClock.elapsedRealtime()
        if (gap in 0.001f..1f) { val v = 1f / gap; ui.post { act = r; fps += (v - fps) * 0.1f } }
        kick()
    }

    fun size(width: Int, height: Int) { if (width != w || height != h) { w = width; h = height; kick() } }
    fun kick() = synchronized(lock) { dirty = true; lock.notifyAll() }

    fun record() { synchronized(samples) { samples.clear() }; t0 = now(); recording = true }
    val recorded get() = if (recording) now() - t0 else 0f

    /** يوقف ويكتب المفاتيح (ويا الصوت إذا موجود) كخطوة تراجع وحدة. */
    fun finish(audio: ByteArray?, cutEnd: Float = 0f): JSONObject? {
        if (!recording) return null
        recording = false
        val list = synchronized(samples) { ArrayList(samples).also { samples.clear() } }
        // «وحدي»: آخر ثانيتين انت ماشي للجوال حتى توگف التسجيل
        if (cutEnd > 0f && list.size > 2) { val end = list.last().getDouble("t") - cutEnd; if (end - list.first().getDouble("t") > 1.0) while (list.last().getDouble("t") > end) list.removeAt(list.size - 1) }
        // المحرك يرجع من المعاينة أول، والباقي أمر واحد
        val a = obj("from" to from, "body" to body, "gain" to gain).put("samples", JSONArray(list))
        neutral?.let { a.put("neutral", it) }
        if (who != null) a.put("who", who)
        if (only != null) a.put("only", JSONArray(only))
        project.begin()
        return try {
            val r = project.call("perform_write", a) as JSONObject
            if (audio != null) AudioMix.add(project, "تسجيل الأداء", "audio/wav", audio, from.toFloat())
            project.commit(); r
        } catch (e: Exception) { runCatching { project.rollback() }; throw e }
    }

    fun cancelRecording() { recording = false; synchronized(samples) { samples.clear() } }

    fun close() {
        if (closed) return
        closed = true; recording = false
        synchronized(lock) { lock.notifyAll() }
        runCatching { pen?.join(1500) }
        runCatching { project.query("perform_stop", JSONObject()) }
        ui.post { stage = null }
    }

    private var view = floatArrayOf(0f, 0f, 0f)
    /** المستطيل الي نقرب عليه من المشهد. */
    private fun target(): FloatArray {
        val s = project.summary
        val all = bounds ?: floatArrayOf(0f, 0f, s.width.toFloat(), s.height.toFloat())
        val hd = head ?: floatArrayOf(all[0], all[1], all[2], all[1] + (all[3] - all[1]) * 0.4f)
        val b = when (zoom) {
            Zoom.Full -> all
            Zoom.Face -> hd
            // من فوگ الراس للخصر تقريباً، والإيدين تبقى مبينة
            Zoom.Half -> { val hh = hd[3] - hd[1]; val m = (hd[0] + hd[2]) / 2; floatArrayOf(m - hh * 1.5f, hd[1] - hh * 0.35f, m + hh * 1.5f, min(all[3], hd[3] + hh * 1.5f)) }
        }
        val k = if (zoom == Zoom.Half) 1.02f else 1.25f
        val cx = (b[0] + b[2]) / 2; val cy = (b[1] + b[3]) / 2
        val sc = min(w / max((b[2] - b[0]) * k, 20f), h / max((b[3] - b[1]) * k, 20f))
        return floatArrayOf(cx, cy, sc)
    }

    private fun draw() {
        val renderer = Renderer(); val bg = Paint()
        val pool = arrayOfNulls<Bitmap>(3); var n = 0; var q = 1f; var ms = 0f
        while (!closed) {
            synchronized(lock) { while (!dirty && !closed) lock.wait(1000); dirty = false }
            if (closed) break
            if (w < 8 || h < 8) continue
            val t = SystemClock.elapsedRealtime()
            runCatching {
                val u = if (every > 42f && fedAt > 0) (t - fedAt) / every else 2f
                val glide = u < 1.4f
                if (glide) project.query("perform_glide", obj("u" to min(1f, u)))
                // جهاز بطيء: صورة أصغر بدل ما تتقطع
                q = when { ms > 55f -> max(0.35f, q * 0.85f); ms < 22f -> min(1f, q * 1.06f); else -> q }
                val fit = min(1f, 1000f / max(w, h)) * q
                val bw = (w * fit).toInt().coerceAtLeast(8); val bh = (h * fit).toInt().coerceAtLeast(8)
                n = (n + 1) % 3
                val bmp = pool[n]?.takeIf { it.width == bw && it.height == bh } ?: Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888).also { pool[n] = it }
                val want = target()
                if (view[2] == 0f) view = want else for (i in 0..2) view[i] += (want[i] - view[i]) * 0.25f
                val c = Canvas(bmp); bg.color = project.summary.background; c.drawColor(bg.color or 0xFF000000.toInt())
                c.save(); c.scale(fit, fit); c.translate(w / 2f, h / 2f); c.scale(view[2], view[2]); c.translate(-view[0], -view[1])
                renderer.draw(c, project.drawList(shownFrame.toFloat()), project::bitmap)
                c.restore()
                ui.post { if (!closed) stage = bmp }
                if (kotlin.math.abs(want[2] - view[2]) > want[2] * 0.01f || kotlin.math.abs(want[1] - view[1]) > 1f || glide && u < 1f) kick()
            }.onFailure { android.util.Log.w("Risha", "perform draw", it) }
            ms += ((SystemClock.elapsedRealtime() - t) - ms) * 0.2f
        }
    }
}
