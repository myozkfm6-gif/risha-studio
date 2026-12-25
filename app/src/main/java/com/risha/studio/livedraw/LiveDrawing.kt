package com.risha.studio.livedraw

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.LayerInfo
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import kotlin.math.abs

/** إعدادات الدقة، نفس حقول المحرك (live::Opt). */
data class LiveOpt(val size: Int = 1600, val color: Float = 4f, val lines: Float = 0.6f, val speck: Float = 10f, val smooth: Float = 0.5f, val split: Boolean = true) {
    fun json(): String = JSONObject().put("size", size).put("color", color.toDouble()).put("lines", lines.toDouble()).put("speck", speck.toDouble()).put("smooth", smooth.toDouble()).put("split", split).toString()
    companion object {
        fun of(s: String?): LiveOpt = runCatching { val o = JSONObject(s!!); val d = LiveOpt()
            LiveOpt(o.optInt("size", d.size), o.optDouble("color", 4.0).toFloat(), o.optDouble("lines", 0.6).toFloat(), o.optDouble("speck", 10.0).toFloat(), o.optDouble("smooth", 0.5).toFloat(), o.optBoolean("split", true)) }.getOrDefault(LiveOpt())
    }
}

/** مفصل بإحداثيات المشروع. [sure] = انلگى من الرسمة مو تقدير. */
data class LiveJoint(val name: String, val x: Float, val y: Float, val sure: Boolean)

val STAGES = listOf("read", "regions", "ink", "lines", "shapes", "parts", "joints", "compare")
val JOINTS = listOf("head", "neck", "hip") + listOf("l", "r").flatMap { s -> listOf("shoulder", "elbow", "wrist", "hand", "thigh", "knee", "foot").map { "${it}_$s" } }

/** الصورة مثل ما نعطيها للمحرك. */
class LiveSource(val name: String, val bytes: ByteArray, val preview: Bitmap, val reduced: Boolean)

/** جلسة رسم حي: صورة ← تحليل بالخلفية بمراحل ← مشروع مؤقت يتعدل ← مشروع بالمخزن. */
class LiveDrawing(private val ctx: Context) {
    // مجالها إلها: إغلاق الشاشة ما يقطع المحرك بالنص، نطلب منه يوگف وننظف وراه
    private val scope = CoroutineScope(kotlinx.coroutines.SupervisorJob() + Dispatchers.Main.immediate)
    private val prefs = ctx.getSharedPreferences("risha", 0)
    var opt by mutableStateOf(LiveOpt.of(prefs.getString(KEY, null)))
    var source by mutableStateOf<LiveSource?>(null); private set
    var project by mutableStateOf<Project?>(null); private set
    var report by mutableStateOf<JSONObject?>(null); private set
    var layers by mutableStateOf<List<LayerInfo>>(emptyList()); private set
    var original by mutableStateOf<Bitmap?>(null); private set
    var result by mutableStateOf<Bitmap?>(null); private set
    var difference by mutableStateOf<Bitmap?>(null); private set
    var focus by mutableStateOf<Bitmap?>(null); private set
    val joints = mutableStateListOf<LiveJoint>()
    var rig by mutableStateOf<JSONObject?>(null); private set
    var busy by mutableStateOf(false); private set
    var draftOnly by mutableStateOf(false); private set
    var paused by mutableStateOf(false); private set
    var stage by mutableIntStateOf(0); private set
    var part by mutableStateOf(0f); private set
    /** مفتاح رسالة (LiveText)، وبعدها تفصيل اختياري. */
    var problem by mutableStateOf<String?>(null)
    var detail by mutableStateOf(""); private set
    var selected by mutableStateOf<Long?>(null); private set
    var edited by mutableStateOf(false); private set
    private val renamed = HashSet<Long>()
    @Volatile private var stop = false
    private var job: Job? = null
    /** المحرك هسه يشتغل لهالجلسة (أوامر الإيقاف لازم ما توصل لجلسة ثانية). */
    private var mine = false

    fun load(name: String, read: () -> ByteArray?) {
        if (busy) return
        busy = true; problem = null; stage = 0; part = 0f
        job = scope.launch {
            val s = withContext(Dispatchers.IO) { runCatching { prepare(name, read()!!) } }
            busy = false
            s.onSuccess { clear(); source = it; if (it.reduced) problem = "e_big" }.onFailure { problem = if (it is OutOfMemoryError) "e_fail" else "e_read" }
        }
    }

    private fun clear() {
        val old = project; project = null; report = null; layers = emptyList(); original = null; result = null; difference = null; focus = null; joints.clear(); rig = null; selected = null; edited = false; renamed.clear(); draftOnly = false
        old?.close()
    }

    /** التحليل: نسخة صغيرة سريعة تنعرض أول، وبعدها الدقة الكاملة. */
    fun analyse() {
        val s = source ?: return
        if (busy) return
        busy = true; stop = false; paused = false; problem = null; stage = 0; part = 0f
        job = scope.launch { gate.withLock {
            mine = true
            val watch = launch { while (true) { Native.nLiveControl(if (stop) 2 else if (paused) 1 else 0); val v = Native.nLiveProgress(); stage = (v / 10000).coerceIn(0, STAGES.lastIndex); part = v % 10000 / 1000f; delay(60) } }
            try {
                val full = opt; if (stop) throw LiveError("cancelled")
                if (full.size > 900) { show(work(s, full.copy(size = 600))); draftOnly = true; if (stop) throw LiveError("cancelled") }
                show(work(s, full)); draftOnly = false
                prefs.edit().putString(KEY, full.json()).apply()
            } catch (e: CancellationException) { throw e } catch (e: Throwable) {
                val m = e.message.orEmpty(); problem = when (m) { "cancelled" -> "cancelled"; "small" -> "e_small"; else -> "e_fail" }; detail = if (problem == "e_fail") m else ""
            } finally { watch.cancel(); mine = false; busy = false; paused = false; Native.nLiveControl(0) }
        } }
    }
    fun pause(on: Boolean) { if (busy) { paused = on; if (mine) Native.nLiveControl(if (on) 1 else 0) } }
    fun cancel() { stop = true; paused = false; if (mine) Native.nLiveControl(2) }

    private class Done(val p: Project, val note: JSONObject, val original: Bitmap, val result: Bitmap, val diff: Bitmap)
    private class LiveError(m: String) : Exception(m)

    private suspend fun work(s: LiveSource, o: LiveOpt): Done = withContext(Dispatchers.Default + NonCancellable) {
        val b = Native.nLiveDraw(s.name, s.bytes, o.json()); if (b.isEmpty()) throw LiveError(Native.nLastError())
        val p = Project.openBytes(b, null).first
        try { val note = JSONObject(p.summary.meta.getValue("live_draw")); val r = draw(p, 0); val a = reference(p, r.width, r.height); Done(p, note, a, r, difference(a, r)) } catch (e: Throwable) { p.close(); throw e }
    }

    private fun show(d: Done) {
        clear(); project = d.p; report = d.note; original = d.original; result = d.result; difference = d.diff; layers = d.p.summary.layers
        val j = d.note.optJSONArray("joints") ?: JSONArray()
        for (i in 0 until j.length()) j.getJSONObject(i).let { joints.add(LiveJoint(it.getString("name"), it.getDouble("x").toFloat(), it.getDouble("y").toFloat(), it.optDouble("sure", 1.0) >= 0.6)) }
    }

    // ---- تصحيح الأجزاء ----

    val drawn get() = layers.filter { it.kind == "draw" }
    fun select(id: Long?) { selected = id; focus = null; if (id != null) paint(false) }
    private var paints = 0
    /** الرسم والمقارنة بالخلفية، وآخر طلب بس ينعرض. */
    private fun paint(all: Boolean) {
        val p = project ?: return; val id = selected; val a = original; val n = ++paints
        scope.launch {
            val r = withContext(Dispatchers.Default) { runCatching { val f = id?.let { draw(p, it) }; if (all) { val b = draw(p, 0); Triple(f, b, a?.let { difference(it, b) }) } else Triple(f, null, null) }.getOrNull() }
            if (r == null || p !== project) return@launch
            if (all) { if (n == paints || r.second != null) { result = r.second; difference = r.third } }
            if (id == selected) focus = r.first
        }
    }

    private fun edit(block: (Project) -> Unit) {
        val p = project ?: return; if (busy) return
        problem = null
        runCatching { block(p) }.onFailure { problem = "e_fail"; detail = it.message.orEmpty() }.onSuccess { edited = true }
        layers = p.summary.layers
        if (layers.none { it.id == selected }) { selected = null; focus = null }
        paint(true)
    }
    fun undo() = edit { it.undo() }
    fun visible(l: LayerInfo) = edit { it.exec(cmd("set_layer", "id" to l.id, "visible" to !l.visible)) }
    fun rename(id: Long, name: String) { if (name.isNotBlank()) { renamed.add(id); edit { it.exec(cmd("set_layer", "id" to id, "name" to name.trim())) } } }
    fun retype(id: Long, part: String) { renamed.remove(id); edit { it.call("live_part", obj("layer" to id, "part" to part)) } }
    /** +1 لگدام، -1 لورا. المرجع والخلفية يبقون جوه. */
    fun move(id: Long, by: Int) { val at = layers.indexOfFirst { it.id == id }; val to = at + by; if (to in layers.indices && layers[to].kind == "draw") edit { it.exec(cmd("move_layer", "id" to id, "to" to to)) } }
    fun merge(id: Long) { val at = layers.indexOfFirst { it.id == id }; if (at > 0 && layers[at - 1].kind == "draw") { val below = layers[at - 1].id; edit { it.call("merge_down", obj("layer" to id)); selected = below } } }
    fun remove(id: Long) = edit { it.exec(cmd("remove_layer", "id" to id)) }
    fun title(l: LayerInfo, t: LiveText): String = if (l.id in renamed || l.part == null) l.name else t.part(l.part).ifBlank { l.name }

    // ---- العظام ----

    fun moveJoint(name: String, x: Float, y: Float) { val p = project ?: return; val j = LiveJoint(name, x.coerceIn(0f, p.summary.width.toFloat()), y.coerceIn(0f, p.summary.height.toFloat()), true); val i = joints.indexOfFirst { it.name == name }; if (i >= 0) joints[i] = j else joints.add(j); edited = true; rig = null }
    fun removeJoint(name: String) { joints.removeAll { it.name == name }; edited = true; rig = null }
    val canRig get() = joints.any { it.name == "hip" } && joints.any { it.name == "neck" }
    fun buildRig() {
        if (!canRig) { problem = "need"; return }
        edit { p -> rig = null; rig = p.call("live_rig", obj("joints" to JSONArray(joints.map { JSONObject().put("name", it.name).put("x", it.x.toDouble()).put("y", it.y.toDouble()) }))) as JSONObject }
    }

    /** يسلّم المشروع: أسماء الطبقات بلغة الشاشة، والعظام تبقى بأسمائها الي يعرفها المحرك. */
    fun hand(t: LiveText): Project? {
        val p = project ?: return null; if (busy) return null
        if (t.lang != "ar") { p.begin(); layers.forEach { l -> if (l.id !in renamed && l.part != null) p.exec(cmd("set_layer", "id" to l.id, "name" to t.part(l.part))) }; p.commit() }
        project = null; return p
    }
    /** إغلاق الشاشة: نوقف التحليل وننتظر المحرك يخلص قبل ما نسد المشروع. */
    fun dispose() { cancel(); val j = job; job = null; if (j != null && j.isActive) j.invokeOnCompletion { project?.close(); project = null } else { project?.close(); project = null } }

    companion object {
        /** تحليل واحد بالمرة: الذاكرة والتقدم مشتركين. */
        private val gate = Mutex()
        private const val KEY = "livedraw_opt"
        /** أوسع ضلع للصور المعروضة. */
        private const val VIEW = 1200f
        private fun scale(p: Project) = minOf(1f, VIEW / maxOf(p.summary.width, p.summary.height))

        /** رسمة المشروع، أو طبقة وحدها على خلفية شفافة. */
        fun draw(p: Project, only: Long): Bitmap {
            val k = scale(p); if (only == 0L) return Renderer().renderFrame(p, 0f, k)
            val b = Bitmap.createBitmap((p.summary.width * k).toInt().coerceAtLeast(1), (p.summary.height * k).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            Canvas(b).apply { scale(k, k); Renderer().draw(this, p.drawList(0f, only), p::bitmap) }; return b
        }
        private fun reference(p: Project, w: Int, h: Int): Bitmap {
            val src = p.bitmap(p.summary.layers.first { it.part == "reference" }.asset!!)!!
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            Canvas(b).apply { drawColor(-1); drawBitmap(src, null, android.graphics.Rect(0, 0, w, h), Paint(Paint.FILTER_BITMAP_FLAG)) }
            p.dropImages(); return b
        }
        /** خريطة الفرق: المطابق رمادي باهت، وكل ما زاد الفرق يصير أصفر وبعده أحمر. */
        fun difference(a: Bitmap, b: Bitmap): Bitmap {
            val w = a.width; val h = a.height; val x = IntArray(w * h); val y = IntArray(w * h); a.getPixels(x, 0, w, 0, 0, w, h)
            (if (b.width == w && b.height == h) b else Bitmap.createScaledBitmap(b, w, h, true)).getPixels(y, 0, w, 0, 0, w, h)
            for (i in x.indices) { val p = x[i]; val q = y[i]
                val d = maxOf(abs((p shr 16 and 255) - (q shr 16 and 255)), abs((p shr 8 and 255) - (q shr 8 and 255)), abs((p and 255) - (q and 255)))
                x[i] = if (d <= 12) { val g = 205 + ((p shr 8 and 255) * 40 / 255); (255 shl 24) or (g shl 16) or (g shl 8) or g } else { val t = ((d - 12) / 90f).coerceAtMost(1f); (255 shl 24) or (255 shl 16) or ((200 * (1 - t)).toInt() shl 8) or 30 } }
            return Bitmap.createBitmap(x, w, h, Bitmap.Config.ARGB_8888)
        }

        /** يجهز البايتات: PNG/JPG/WebP تمر مثل ما هي بدقتها؛ الي مدوّرة بمعلومات الكاميرا أو صيغة ثانية أو أكبر من ذاكرة الجهاز تنحول PNG. */
        fun prepare(name: String, bytes: ByteArray): LiveSource {
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeByteArray(bytes, 0, bytes.size, o)
            require(o.outWidth > 0 && o.outHeight > 0) { "image" }
            val title = name.substringBeforeLast('.').ifBlank { "رسم حي" }.take(60)
            val limit = Runtime.getRuntime().maxMemory() / 24; val area = o.outWidth.toLong() * o.outHeight
            var ss = 1; while (area / (ss.toLong() * ss) > limit.coerceIn(4_000_000, 40_000_000)) ss *= 2
            val turn = when (runCatching { android.media.ExifInterface(bytes.inputStream()).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1) }.getOrDefault(1)) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f }
            val direct = o.outMimeType in setOf("image/png", "image/jpeg", "image/webp") && turn == 0f && ss == 1
            var view = ss; while (maxOf(o.outWidth, o.outHeight) / view > 1600) view *= 2
            if (direct) return LiveSource(title, bytes, BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = view })!!, false)
            var b = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = ss })!!
            if (turn != 0f) b = Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postRotate(turn) }, true)
            val png = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray(); val k = minOf(1f, 1600f / maxOf(b.width, b.height))
            return LiveSource(title, png, if (k < 1f) Bitmap.createScaledBitmap(b, (b.width * k).toInt().coerceAtLeast(1), (b.height * k).toInt().coerceAtLeast(1), true) else b, ss > 1)
        }
    }
}
