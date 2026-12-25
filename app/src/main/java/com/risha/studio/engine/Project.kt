package com.risha.studio.engine

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File

class EngineError(msg: String) : Exception(msg)

data class CellInfo(val frame: Int, val strokes: Int)
data class LayerInfo(
    val id: Long, val name: String, val kind: String, val visible: Boolean, val locked: Boolean,
    val opacity: Float, val blend: String, val bone: Long?, val cells: List<CellInfo>, val asset: Long?,
    val clip: Long? = null, val clipInvert: Boolean = false, val symbolOf: Long? = null,
    /** أكثر من أب بأوزان: (عظمة، وزن). */
    val parents: List<Pair<Long, Float>> = emptyList(),
    /** العمق ثلاثي الأبعاد. */
    val z3d: Float = 0f,
    /** أي جزء من الشخصية (رسم حي، موهو): head، arm_upper_l… */
    val part: String? = null,
)
data class BoneInfo(val id: Long, val name: String, val parent: Long?, val length: Float, val color: Int)
data class TrackInfo(val targetType: String, val targetId: Long, val channel: String, val keys: List<Float>)

data class Summary(
    val name: String = "", val width: Int = 1920, val height: Int = 1080, val fps: Int = 24, val frames: Int = 48,
    val background: Int = -1, val dirty: Boolean = false, val canUndo: Boolean = false, val canRedo: Boolean = false,
    val layers: List<LayerInfo> = emptyList(), val bones: List<BoneInfo> = emptyList(), val tracks: List<TrackInfo> = emptyList(),
    val meta: Map<String, String> = emptyMap(),
) {
    /** إطارات فيها مفاتيح (لأي عظمة/طبقة) — لعرضها على الخط الزمني. */
    val keyFrames: Set<Int> by lazy { HashSet<Int>().also { o -> tracks.forEach { t -> t.keys.forEach { o.add(it.toInt()) } } } }
    fun keyFramesOf(boneId: Long): Set<Int> = tracks.filter { it.targetType == "bone" && it.targetId == boneId }.flatMap { t -> t.keys.map { it.toInt() } }.toSet()
}

/**
 * مشروع ريشة مفتوح. كل تعديل يمر بأوامر النواة (تراجع/إعادة)؛ هذا الصنف لا يخزن نسخة ثانية من البيانات.
 * [revision] يتغير بعد كل تعديل حتى تعيد الواجهة الرسم.
 */
class Project private constructor(private var handle: Long, var file: File?) {
    var revision by mutableIntStateOf(0)
        private set
    var summary by mutableStateOf(Summary())
        private set
    /** صور المشروع المفتوحة: الأقدم استعمالاً تنشال من الذاكرة إذا تعدّت الحد، وترجع تنفتح من المشروع وقت الحاجة. */
    private class Img(val b: Bitmap, var used: Long)
    private val bitmaps = LinkedHashMap<Long, Img>(16, 0.75f, true)
    private var held = 0L
    /** خيط الرسم والحفظ يقرون المشروع ويا الشاشة: الإغلاق ينتظرهم يخلصون (وإلا ينهار). */
    private val gate = java.util.concurrent.locks.ReentrantReadWriteLock()
    private inline fun <T> using(block: () -> T): T { val l = gate.readLock(); l.lock(); try { check(handle != 0L) { "closed" }; return block() } finally { l.unlock() } }

    private var have = JSONObject()

    init { refresh(); Mem.watch(this) { it.dropImages() } }

    companion object {
        /** أوامر ما تنسجّل بالماكرو (تنقّل وتراجع وحفظ). */
        val NOT_RECORDED = setOf("undo", "redo", "begin", "commit", "rollback", "set_reveal", "set_meta", "save", "autosave_snapshot")
        fun create(name: String, w: Int, h: Int, fps: Int, frames: Int, file: File?): Project {
            Native.load()
            val h0 = Native.nCreate(name, w, h, fps, frames)
            if (h0 == 0L) throw EngineError(Native.nLastError())
            return Project(h0, file)
        }

        /** يفتح ملفاً؛ يرجع للنسخة الاحتياطية تلقائياً إن كان تالفاً. التحذيرات في [warnings]. */
        fun open(file: File): Pair<Project, String> {
            Native.load()
            val h0 = Native.nOpenPath(file.absolutePath)
            if (h0 == 0L) throw EngineError(Native.nLastError().ifBlank { "تعذّر فتح المشروع" })
            return Project(h0, file) to Native.nLastError()
        }

        fun openBytes(bytes: ByteArray, file: File?): Pair<Project, String> {
            Native.load()
            val h0 = Native.nOpenBytes(bytes)
            if (h0 == 0L) throw EngineError(Native.nLastError().ifBlank { "الملف ليس مشروع ريشة" })
            return Project(h0, file) to Native.nLastError()
        }
    }

    val isOpen get() = handle != 0L
    val nativeHandle: Long get() = handle

    fun close() {
        val l = gate.writeLock(); l.lock()
        try { if (handle != 0L) { Native.nFree(handle); handle = 0 } } finally { l.unlock() }
        synchronized(this) { bitmaps.values.forEach { it.b.recycle() }; bitmaps.clear(); held = 0 }
    }

    /** مسجّل الماكرو: إذا مو null ينادى بكل أمر يغيّر المشروع ونجح (حتى نعيده بعدين). */
    @Volatile var recorder: ((String, JSONObject?) -> Unit)? = null

    /** نداء عام للنواة. يرمي [EngineError] عند الخطأ (المشروع لا يتغير). */
    fun call(method: String, args: JSONObject? = null, touch: Boolean = true): Any? {
        val r = using { Native.nCall(handle, method, args?.toString() ?: "") }
        if (r.startsWith("err:")) throw EngineError(r.substring(4))
        if (touch && method !in NOT_RECORDED) recorder?.invoke(method, args?.let { JSONObject(it.toString()) })
        val body = r.removePrefix("ok:")
        if (touch) refresh()
        return when {
            body == "null" -> null
            body.startsWith("{") -> JSONObject(body)
            body.startsWith("[") -> JSONArray(body)
            body == "true" -> true
            body == "false" -> false
            else -> body.toDoubleOrNull() ?: body
        }
    }

    /** يضيف شخصية من بايتات مشروع ‎.risha‎ ثاني (أمر واحد قابل للتراجع). */
    fun addCharacter(bytes: ByteArray): JSONObject {
        val r = using { Native.nAddCharacter(handle, bytes) }
        if (!r.startsWith("ok:")) throw EngineError(r.removePrefix("err:"))
        refresh()
        return JSONObject(r.removePrefix("ok:"))
    }

    fun exec(cmd: JSONObject): Any? = call("exec", cmd)
    fun undo() = call("undo")
    fun redo() = call("redo")
    /** [call] بنص جاهز: تسجيل الكاميرا الطويل ينكتب بدون ما ينبني ككائنات بالذاكرة. */
    fun callText(method: String, args: String): Any? {
        val r = using { Native.nCall(handle, method, args) }
        if (r.startsWith("err:")) throw EngineError(r.substring(4))
        recorder?.invoke(method, JSONObject(args))
        refresh()
        return r.removePrefix("ok:").let { if (it.startsWith("{")) JSONObject(it) else null }
    }

    fun begin() = call("begin", touch = false)
    fun commit() = call("commit")
    fun rollback() = call("rollback")

    /** نفس [query] بنص جاهز: للقوائم الضخمة (صوت) بدون ما نبني آلاف الكائنات. */
    fun queryText(method: String, args: String): Any? {
        val r = using { Native.nCall(handle, method, args) }
        if (r.startsWith("err:")) throw EngineError(r.substring(4))
        return r.removePrefix("ok:").let { if (it.startsWith("{")) JSONObject(it) else if (it.startsWith("[")) JSONArray(it) else it }
    }

    fun query(method: String, args: JSONObject): Any? = call(method, args, touch = false)

    /** بصمات القوائم الي عدنا: النواة ترسل بس القائمة الي تغيرت (المشروع الثقيل بيه مئات العظام). */

    @Synchronized fun refresh() {
        val s = using { Native.nCall(handle, "summary_ui", JSONObject().put("have", have).toString()) }
        if (!s.startsWith("ok:")) return
        val o = JSONObject(s.substring(3))
        summary = parseSummary(o, summary)
        have = o.getJSONObject("have")
        revision++
    }

    fun drawList(frame: Float, onlyLayer: Long = 0): FloatArray = using { Native.nDrawList(handle, frame, onlyLayer) }
    /** النقل الحي: [x0,y0,x1,y1] حدود الشخصية وبعدها قائمة رسم طبقاتها بس (بلا كاميرا المشهد). */
    fun castList(frame: Float, layers: LongArray): FloatArray = using { Native.nCastList(handle, frame, layers) }
    fun bones(frame: Float): FloatArray = using { Native.nBones(handle, frame) }

    fun addImageAsset(name: String, bmp: Bitmap): Long {
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
        val id = Native.nAddAsset(handle, name, "image/png", bmp.width, bmp.height, out.toByteArray())
        keep(id, bmp)
        refresh()
        return id
    }

    fun addPngAsset(name: String, png: ByteArray): Long {
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(png, 0, png.size, o)
        val id = Native.nAddAsset(handle, name, "image/png", o.outWidth.coerceAtLeast(1), o.outHeight.coerceAtLeast(1), png)
        refresh()
        return id
    }

    @Synchronized fun bitmap(id: Long): Bitmap? {
        val now = android.os.SystemClock.uptimeMillis()
        bitmaps[id]?.let { it.used = now; return it.b }
        val b = using { Native.nAsset(handle, id) }
        if (b.isEmpty()) return null
        val bmp = try { BitmapFactory.decodeByteArray(b, 0, b.size) } catch (e: OutOfMemoryError) {
            // الذاكرة خلصت: نفرّغ كل شي ونجرب مرة ثانية، وإذا بعدها ما تكفي نعرض الصورة بنص الدقة (الأصل يبقى بالمشروع)
            Mem.trim()
            try { BitmapFactory.decodeByteArray(b, 0, b.size) } catch (e: OutOfMemoryError) {
                runCatching { BitmapFactory.decodeByteArray(b, 0, b.size, BitmapFactory.Options().apply { inSampleSize = 2 }) }.getOrNull()
            }
        } ?: return null
        keep(id, bmp)
        return bmp
    }
    @Synchronized private fun keep(id: Long, b: Bitmap) {
        val now = android.os.SystemClock.uptimeMillis()
        bitmaps.put(id, Img(b, now))?.let { held -= it.b.allocationByteCount }
        held += b.allocationByteCount
        if (held <= Mem.imageBudget) return
        val it = bitmaps.entries.iterator()
        // الصور الي انرسمت قبل شوي (نفس الإطار) تبقى، حتى ما نفتحها ونسدها كل إطار
        while (held > Mem.imageBudget && it.hasNext()) { val e = it.next(); if (e.key == id || now - e.value.used < Mem.FRESH) continue; held -= e.value.b.allocationByteCount; it.remove() }
    }
    @Synchronized fun dropImages() { bitmaps.clear(); held = 0 }
    val imagesHeld @Synchronized get() = held

    private val saveLock = Any()
    /** حفظ ذري. */
    fun save(to: File? = file) = synchronized(saveLock) {
        val f = to ?: throw EngineError("لا يوجد مسار للحفظ")
        f.parentFile?.mkdirs()
        runCatching { Versions.snapshot(f) }
        val err = using { Native.nSave(handle, f.absolutePath) }
        if (err.isNotEmpty()) throw EngineError(err)
        file = f
        refresh()
    }

    /** مسودة الاسترجاع (للانطفاء المفاجئ): ما تلمس الملف الأصلي ولا حالة «محفوظ». */
    fun draft(to: File): Boolean = using { Native.nDraft(handle, to.absolutePath) }.isEmpty()

    fun saveBytes(): ByteArray = Native.nSaveBytes(handle)
    /** تصدير بلغة محرك ثاني (moho | adobe | blender) لملف. يرجع JSON بالملاحظات أو error. */
    fun exportForeign(target: String, path: String): String = Native.nExport(handle, target, path)

    private fun parseSummary(o: JSONObject, old: Summary): Summary {
        fun JSONObject.optLongOrNull(k: String): Long? = if (isNull(k) || !has(k)) null else getLong(k)
        val layers = o.optJSONArray("layers").let { a -> if (a == null) old.layers else
            (0 until a.length()).map { i ->
                val l = a.getJSONObject(i)
                val cells = l.getJSONArray("cells").let { c -> (0 until c.length()).map { j -> c.getJSONArray(j).let { CellInfo(it.getInt(0), it.getInt(1)) } } }
                LayerInfo(l.getLong("id"), l.getString("name"), l.getString("kind"), l.getBoolean("visible"), l.getBoolean("locked"),
                    l.getDouble("opacity").toFloat(), l.getString("blend"), l.optLongOrNull("bone"), cells, l.optLongOrNull("asset"),
                    l.optLongOrNull("clip"), l.optBoolean("clip_invert", false), l.optLongOrNull("symbol_of"),
                    l.optJSONArray("parents")?.let { p -> (0 until p.length()).map { k -> p.getJSONArray(k).let { it.getLong(0) to it.getDouble(1).toFloat() } } } ?: emptyList(),
                    l.optDouble("z3d", 0.0).toFloat(), if (l.isNull("part")) null else l.optString("part"))
            }
        }
        val bones = o.optJSONArray("bones").let { a -> if (a == null) old.bones else
            (0 until a.length()).map { i ->
                val b = a.getJSONObject(i)
                BoneInfo(b.getLong("id"), b.getString("name"), b.optLongOrNull("parent"), b.getDouble("length").toFloat(), b.optLong("color").toInt())
            }
        }
        val tracks = o.optJSONArray("tracks").let { a -> if (a == null) old.tracks else
            (0 until a.length()).map { i ->
                val t = a.getJSONObject(i)
                val tg = t.getJSONObject("target")
                val keys = t.getJSONArray("keys").let { k -> (0 until k.length()).map { j -> k.getDouble(j).toFloat() } }
                TrackInfo(tg.getString("type"), tg.optLong("id", 0L), t.getString("channel"), keys)
            }
        }
        val meta = o.optJSONObject("meta")?.let { m -> m.keys().asSequence().associateWith { m.getString(it) } } ?: old.meta
        return Summary(o.getString("name"), o.getInt("width"), o.getInt("height"), o.getInt("fps"), o.getInt("frames"),
            o.getLong("background").toInt(), o.getBoolean("dirty"), o.getBoolean("can_undo"), o.getBoolean("can_redo"), layers, bones, tracks, meta)
    }
}

/** بناء أوامر JSON بشكل مختصر. */
fun cmd(op: String, vararg kv: Pair<String, Any?>): JSONObject = JSONObject().apply {
    put("op", op)
    for ((k, v) in kv) put(k, v ?: JSONObject.NULL)
}

fun obj(vararg kv: Pair<String, Any?>): JSONObject = JSONObject().apply { for ((k, v) in kv) put(k, v ?: JSONObject.NULL) }

/** النسخ السابقة: قبل كل حفظ (إذا مرّت 3 دقايق على آخر نسخة) ننسخ الملف القديم، ونخلي آخر 10. */
object Versions {
    const val KEEP = 10
    var minGapMs = 3 * 60_000L
    fun dir(f: File) = File(f.parentFile, ".versions/" + f.nameWithoutExtension)
    fun list(f: File): List<File> = dir(f).listFiles { x -> x.extension == "risha" }?.sortedByDescending { it.name } ?: emptyList()
    fun snapshot(f: File) {
        if (!f.isFile || f.length() == 0L) return
        val d = dir(f); d.mkdirs()
        val last = list(f).firstOrNull()
        if (last != null && System.currentTimeMillis() - last.lastModified() < minGapMs) return
        f.copyTo(File(d, "%013d.risha".format(System.currentTimeMillis())), overwrite = true)
        list(f).drop(KEEP).forEach { it.delete() }
    }
    fun timeOf(v: File): Long = v.nameWithoutExtension.toLongOrNull() ?: v.lastModified()
}
