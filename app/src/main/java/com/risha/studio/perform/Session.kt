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
class PerformSession(val project: Project, val from: Int, private val who: String?, private val body: Boolean, private val only: List<String>?, private val partner: String? = null) {
    /** ممثلين اثنين قدام نفس الكاميرا. */
    val people = if (partner != null) 2 else 1
    private val actors = listOfNotNull(Pair(who, 0), partner?.let { Pair(it, 1) })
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
    /** القراءة نص مو كائن: دقيقتين بالجسم والأصابع كانت تاكل عشرات الميگات وتوگف الجهاز الضعيف. */
    private class Sample(val t: Float, val text: String)
    private val samples = List(2) { ArrayList<Sample>() }
    private var t0 = 0f
    private val born = SystemClock.elapsedRealtimeNanos()
    fun now() = (SystemClock.elapsedRealtimeNanos() - born) / 1e9f

    private val neutral = arrayOfNulls<JSONObject>(2)
    private val steady = IntArray(2)
    private val set = BooleanArray(2)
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
        val rs = actors.map { (w, slot) ->
            val a = obj("frame" to from, "body" to body, "slot" to slot)
            if (w != null) a.put("who", w)
            if (only != null) a.put("only", JSONArray(only))
            project.query("perform_start", a) as JSONObject
        }
        val r = rs[0]
        fun box(k: String) = r.optJSONArray(k)?.let { b -> FloatArray(4) { i -> b.getDouble(i).toFloat() } }
        bounds = box("bounds"); head = box("head")
        // الاثنين يبقون بالصورة، ومقاس الراس راس الأول
        if (rs.size > 1) { rs[1].optJSONArray("bounds")?.let { b -> val o = FloatArray(4) { b.getDouble(it).toFloat() }; bounds = bounds?.let { a -> floatArrayOf(min(a[0], o[0]), min(a[1], o[1]), max(a[2], o[2]), max(a[3], o[3])) } ?: o }; zoom = Zoom.Full }
        parts = r.getJSONArray("parts").let { p -> (0 until p.length()).map(p::getString) }
        if (parts == listOf("mouth")) zoom = Zoom.Face
        pen = Thread({ draw() }, "risha-perform").apply { isDaemon = true; start() }
        kick()
    }

    /** يعاير على وجهك هسه (باوع گدامك وأنت مرتاح). */
    fun calibrate() { steady.fill(0); set.fill(false); calibrated = false }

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
    fun feed(raw: JSONObject) = feed(listOf(raw))
    /** قراءة لكل ممثل بنفس اللحظة. الي غاب عن الصورة تبقى شخصيته على آخر وضع. */
    fun feed(all: List<JSONObject>) {
        if (closed || all.isEmpty()) return
        val t = all[0].getDouble("t").toFloat()
        val gap = t - lastFeed; lastFeed = t
        val glide = every > 42f
        var r: JSONObject? = null
        actors.forEach { (_, slot) ->
            val raw = all.getOrNull(slot) ?: return@forEach
            if (people > 1 && !raw.has("shapes") && !raw.has("pose")) { steady[slot] = 0; return@forEach }
            one(slot, raw, t, glide).also { if (r == null) r = it }
        }
        if (gap in 0.001f..0.5f) every += (gap * 1000f - every) * (if (every == 0f) 1f else 0.2f)
        fedAt = SystemClock.elapsedRealtime()
        if (gap in 0.001f..1f) { val v = 1f / gap; val q = r; ui.post { if (q != null) act = q; fps += (v - fps) * 0.1f } }
        kick()
    }
    /** آخر قياس من المايك [الفتحة، الحدة]: بعيد عن الكاميرا ووجهك ما ينقري؟ الفم يتبع صوتك. */
    @Volatile var voice: FloatArray? = null
    private fun one(slot: Int, raw: JSONObject, t: Float, glide: Boolean): JSONObject? {
        val v = voice
        if (v != null && people == 1 && !raw.has("shapes") && !raw.has("voice")) raw.put("voice", JSONArray().put(v[0].toDouble()).put(v[1].toDouble()))
        val rec = recording
        val text = if (rec) raw.toString() else null
        // بعيد ومبيّن كلك: الوجه صغير وما ينقري، فالوقفة تكفي للمعايرة
        val face = raw.has("shapes") || body && legsSeen(raw)
        if (face && !set[slot]) {
            // عشر قراءات متتالية والوجه مبيّن = نثبت وجه الراحة
            if (++steady[slot] >= 10) { neutral[slot] = JSONObject(raw.toString()); raw.put("neutral", true); set[slot] = true; if (actors.all { set[it.second] }) ui.post { calibrated = true } }
        } else if (!face) steady[slot] = 0
        val fr = if (rec) from + ((t - t0) * project.summary.fps).toInt() else from
        shownFrame = min(fr, project.summary.frames - 1).coerceAtLeast(0)
        raw.put("frame", shownFrame)
        raw.put("gain", gain.toDouble()).put("glide", glide).put("slot", slot)
        val r = runCatching { project.query("perform_frame", raw) as? JSONObject }.getOrNull()
        if (rec) { synchronized(samples) { if (recording) samples[slot].add(Sample(t, text!!)) }; if (slot == 0) follow(raw) }
        return r
    }

    fun size(width: Int, height: Int) { if (width != w || height != h) { w = width; h = height; kick() } }
    fun kick() = synchronized(lock) { dirty = true; lock.notifyAll() }

    /** ربط إشارات الوجه بالعصي. */
    @Volatile var links: Map<String, Long> = emptyMap()
    /** مفاتيح إضافية تنكتب بعد الأداء: أزرار التبديل وعصي الوجه. */
    private val cues = ArrayList<Pair<String, JSONObject>>()
    private val last = HashMap<String, Float>()
    private fun frameNow() = min(from + ((now() - t0) * project.summary.fps).toInt(), project.summary.frames - 1).coerceAtLeast(0)
    fun trigger(id: Long, option: Int) = synchronized(cues) { if (recording) cues.add("switch_set" to obj("id" to id, "option" to option, "frame" to frameNow())) }
    private fun follow(raw: JSONObject) {
        val map = links
        val shapes = raw.optJSONObject("shapes") ?: return
        if (map.isEmpty()) return
        val f = frameNow()
        synchronized(cues) {
            for (sig in FaceSignal.entries) {
                val id = map[sig.key] ?: continue
                val v = sig.read(shapes)
                if (kotlin.math.abs(v - (last[sig.key] ?: 0f)) < 0.08f && last.containsKey(sig.key)) continue
                last[sig.key] = v
                cues.add("controller_release" to obj("id" to id, "x" to (if (sig.side) v else 0f), "y" to (if (sig.side) 0f else -v), "key" to true, "frame" to f))
            }
        }
    }
    fun record() { synchronized(samples) { samples.forEach { it.clear() } }; synchronized(cues) { cues.clear(); last.clear() }; t0 = now(); recording = true }
    val recorded get() = if (recording) now() - t0 else 0f

    /** يوقف ويكتب المفاتيح (ويا الصوت إذا موجود) كخطوة تراجع وحدة. */
    fun finish(audio: ByteArray?, cutEnd: Float = 0f): JSONObject? {
        if (!recording) return null
        recording = false
        val lists = synchronized(samples) { samples.map { l -> ArrayList(l).also { l.clear() } } }
        // «وحدي»: آخر ثانيتين انت ماشي للجوال حتى توگف التسجيل
        for (list in lists) if (cutEnd > 0f && list.size > 2) { val end = list.last().t - cutEnd; if (end - list.first().t > 1f) while (list.last().t > end) list.removeAt(list.size - 1) }
        // المحرك يرجع من المعاينة أول، والباقي أمر واحد
        val seen = actors.filter { lists[it.second].size >= 2 }.ifEmpty { listOf(actors[0]) }
        project.begin()
        return try {
            var r = JSONObject()
            for ((w, slot) in seen) {
                val a = obj("from" to from, "body" to body, "gain" to gain, "start" to t0)
                neutral[slot]?.let { a.put("neutral", it) }
                if (w != null) a.put("who", w)
                if (only != null) a.put("only", JSONArray(only))
                val one = project.callText("perform_write", join(a, lists[slot])) as JSONObject
                r = if (r.length() == 0) one else r.put("keys", r.optInt("keys") + one.optInt("keys")).put("to", max(r.optInt("to"), one.optInt("to")))
            }
            synchronized(cues) { ArrayList(cues).also { cues.clear() } }.forEach { (m, a) -> project.call(m, a) }
            if (audio != null) AudioMix.add(project, "تسجيل الأداء", "audio/wav", audio, from.toFloat())
            project.commit(); r
        } catch (e: Exception) { runCatching { project.rollback() }; throw e }
    }

    /** {…, "samples":[…]} بنص واحد. القائمة تفرغ وهي تنكتب حتى الذاكرة ما تتضاعف. */
    private fun join(a: JSONObject, list: ArrayList<Sample>): String {
        val head = a.toString()
        val b = StringBuilder(head.length + 16 + list.sumOf { it.text.length + 1 })
        b.append(head, 0, head.length - 1).append(",\"samples\":[")
        for (i in list.indices) { if (i > 0) b.append(','); b.append(list[i].text) }
        list.clear()
        return b.append("]}").toString()
    }

    fun cancelRecording() { recording = false; synchronized(samples) { samples.forEach { it.clear() } } }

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
                // نرسم المكان الي تكون بيه الشخصية من تطلع الصورة: الجهاز البطيء جان يبدي ورا القراءة مباشرة فتبقى الشخصية مكانها
                val u = if (every > 42f && fedAt > 0) (t - fedAt + ms) / every else 2f
                val glide = u < 1.4f
                if (glide) project.query("perform_glide", obj("u" to min(1f, u), "t" to now()))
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
