package com.risha.studio.market

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** ورقة لقطات: كل خلية إطار (أو اتجاه). */
data class Sheet(val path: String, val w: Int, val h: Int, val cols: Int, val n: Int) {
    /** أول خلية وحدها: صورة ثابتة بدقتها الكاملة، بلا ما تنفتح الورقة كلها. */
    val still get() = Sheet("$path#still", w, h, 1, 1)
}
data class Item(val id: String, val name: String, val price: Int, val sky: Long, val ground: Long, val kind: String, val bones: Int, val layers: Int,
                val full: Boolean, val loop: Sheet, val turn: Sheet?, val mine: Boolean = false)
data class Order(val no: Int, val at: Long, val total: Int, val names: List<String>)

/**
 * قسم الفنانين (تجريبي): العرض والسلة والطلبات والبيع كلها شغالة على الجهاز، بس ماكو دفع ولا إرسال لأي مكان.
 * البطاقات صور ثابتة؛ ملف الشخصية نفسه ما يدخل التطبيق.
 */
object Market {
    private const val DIR = "market"
    var items by mutableStateOf<List<Item>>(emptyList()); private set
    var orders by mutableStateOf<List<Order>>(emptyList()); private set
    val cart = mutableStateMapOf<String, Int>()

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("risha_market", Context.MODE_PRIVATE)
    private fun mineDir(ctx: Context) = File(ctx.filesDir, DIR).apply { mkdirs() }

    fun load(ctx: Context) {
        val shop = runCatching { parse(JSONArray(ctx.assets.open("$DIR/market.json").bufferedReader().readText()), "a:$DIR/", false) }.getOrDefault(emptyList())
        val mine = runCatching { parse(JSONArray(File(mineDir(ctx), "mine.json").readText()), "f:${mineDir(ctx).path}/", true) }.getOrDefault(emptyList())
        items = mine + shop
        cart.clear()
        runCatching { val o = JSONObject(prefs(ctx).getString("cart", "{}")!!); o.keys().forEach { k -> if (items.any { it.id == k }) cart[k] = o.getInt(k).coerceIn(1, 99) } }
        orders = runCatching { val a = JSONArray(prefs(ctx).getString("orders", "[]")); (0 until a.length()).map { i -> a.getJSONObject(i).let { o -> Order(o.getInt("no"), o.getLong("at"), o.getInt("total"), o.getJSONArray("names").let { n -> (0 until n.length()).map(n::getString) }) } } }.getOrDefault(emptyList())
    }

    private fun color(s: String) = 0xFF000000L or s.removePrefix("#").toLong(16)
    private fun parse(a: JSONArray, base: String, mine: Boolean) = (0 until a.length()).map { i ->
        val o = a.getJSONObject(i); val id = o.getString("id")
        fun sheet(k: String, f: String) = o.optJSONArray(k)?.let { Sheet("$base$f", it.getInt(0), it.getInt(1), it.getInt(2), it.getInt(3)) }
        Item(id, o.getString("name"), o.getInt("price"), color(o.getString("sky")), color(o.getString("ground")), o.optString("kind"), o.optInt("bones"), o.optInt("layers"),
            o.optBoolean("full"), sheet("loop", "$id.webp")!!, sheet("turn", "${id}_turn.webp"), mine)
    }

    // ── السلة ──
    val count get() = cart.values.sum()
    val total get() = cart.entries.sumOf { (k, n) -> (items.firstOrNull { it.id == k }?.price ?: 0) * n }
    fun set(ctx: Context, id: String, n: Int) {
        if (n <= 0) cart.remove(id) else cart[id] = n.coerceAtMost(99)
        prefs(ctx).edit().putString("cart", JSONObject(cart.toMap()).toString()).apply()
    }
    fun add(ctx: Context, id: String) = set(ctx, id, (cart[id] ?: 0) + 1)

    /** طلب تجريبي: ينحفظ على الجهاز بس، وما ينسحب ولا فلس. */
    fun checkout(ctx: Context): Order? {
        if (cart.isEmpty()) return null
        val o = Order((orders.maxOfOrNull { it.no } ?: 1000) + 1, System.currentTimeMillis(), total, cart.entries.mapNotNull { (k, n) -> items.firstOrNull { it.id == k }?.let { if (n > 1) "${it.name} ×$n" else it.name } })
        orders = listOf(o) + orders
        cart.clear()
        prefs(ctx).edit().putString("cart", "{}").putString("orders", JSONArray(orders.map { JSONObject().put("no", it.no).put("at", it.at).put("total", it.total).put("names", JSONArray(it.names)) }).toString()).apply()
        return o
    }

    // ── البيع ──
    /** يصوّر الشخصية من المشروع: ٢٤ لقطة بخلفية شفافة مقصوصة على جسمها. الملف الأصلي يبقى بمكانه. */
    fun publish(ctx: Context, project: File, name: String, price: Int, sky: Long, ground: Long, kind: String, progress: (Float) -> Unit): Item {
        val clean = name.trim(); require(clean.matches(Regex("[A-Za-z0-9 '\\-.]{2,28}"))) { "الاسم بالإنكليزي، من حرفين لـ٢٨ حرف" }
        val (p, _) = Project.open(project)
        try {
            val s = p.summary; val r = Renderer(); val k = (480f / maxOf(s.width, s.height)).coerceAtMost(1f)
            val step = maxOf(1f, minOf(s.frames / 24f, 3f)); val n = minOf(24, s.frames)
            val f = (0 until n).map { i -> r.renderFrame(p, i * step, k, true).also { progress((i + 1f) / n * 0.8f) } }
            try {
                val b = bounds(f) ?: throw IllegalStateException("المشروع فارغ: ماكو رسم يبين")
                val h = 340; val w = (h * b.width() / b.height().toFloat()).toInt().coerceIn(80, 460); val hh = if (b.width() / b.height().toFloat() * h > 460) (460f * b.height() / b.width()).toInt() else h
                val cols = 6; val sheet = Bitmap.createBitmap(w * cols, hh * ((n + cols - 1) / cols), Bitmap.Config.ARGB_8888)
                val c = android.graphics.Canvas(sheet); val paint = android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)
                f.forEachIndexed { i, m -> c.drawBitmap(m, b, android.graphics.Rect(i % cols * w, i / cols * hh, (i % cols + 1) * w, (i / cols + 1) * hh), paint) }
                val id = "mine_${System.currentTimeMillis()}"
                File(mineDir(ctx), "$id.webp").outputStream().use { @Suppress("DEPRECATION") sheet.compress(Bitmap.CompressFormat.WEBP, 88, it) }; sheet.recycle()
                val o = JSONObject().put("id", id).put("name", clean).put("price", price.coerceIn(1, 999)).put("sky", "#%06X".format(sky and 0xFFFFFF)).put("ground", "#%06X".format(ground and 0xFFFFFF)).put("kind", kind)
                    .put("bones", s.bones.size).put("layers", s.layers.size).put("full", false).put("loop", JSONArray(listOf(w, hh, cols, n)))
                val idx = File(mineDir(ctx), "mine.json"); val all = runCatching { JSONArray(idx.readText()) }.getOrDefault(JSONArray())
                idx.writeText(JSONArray(listOf(o) + (0 until all.length()).map { all.getJSONObject(it) }).toString())
                progress(1f)
                val item = parse(JSONArray(listOf(o)), "f:${mineDir(ctx).path}/", true).first()
                return item
            } finally { f.forEach { it.recycle() } }
        } finally { p.close() }
    }

    fun unpublish(ctx: Context, id: String) {
        val idx = File(mineDir(ctx), "mine.json"); val a = runCatching { JSONArray(idx.readText()) }.getOrDefault(JSONArray())
        idx.writeText(JSONArray((0 until a.length()).map { a.getJSONObject(it) }.filter { it.getString("id") != id }).toString())
        File(mineDir(ctx), "$id.webp").delete(); set(ctx, id, 0); load(ctx)
    }

    private fun bounds(l: List<Bitmap>): android.graphics.Rect? {
        var x0 = Int.MAX_VALUE; var y0 = Int.MAX_VALUE; var x1 = -1; var y1 = -1
        l.forEach { b ->
            val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
            for (y in 0 until b.height) { val o = y * b.width; for (x in 0 until b.width) if (px[o + x] ushr 24 > 12) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y } }
        }
        return if (x1 < x0) null else android.graphics.Rect(maxOf(0, x0 - 4), maxOf(0, y0 - 4), minOf(l[0].width, x1 + 5), minOf(l[0].height, y1 + 5))
    }

    // ── الصور ──
    // الورقات الكبيرة تنفتح مرة وتبقى بمخزن محدود؛ بالأجهزة الضعيفة تنفتح بنصف الحجم
    private val cache = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 1024 / 5).toInt()) { override fun sizeOf(k: String, v: Bitmap) = v.byteCount / 1024 }
    fun cached(s: Sheet): Bitmap? = cache.get(s.path)
    @Synchronized fun bitmap(ctx: Context, s: Sheet): Bitmap? = cache.get(s.path) ?: runCatching {
        // بلا تصغير: التصغير على الأجهزة الضعيفة كان يغوش الشخصيات
        val still = s.path.endsWith("#still")
        val p = s.path.removeSuffix("#still").drop(2)
        fun open() = if (s.path.startsWith("a:")) ctx.assets.open(p) else File(p).inputStream()
        val b = if (!still) open().use { BitmapFactory.decodeStream(it) }
        else runCatching {
            @Suppress("DEPRECATION") val d = open().use { android.graphics.BitmapRegionDecoder.newInstance(it, false) }!!
            try { d.decodeRegion(android.graphics.Rect(0, 0, minOf(s.w, d.width), minOf(s.h, d.height)), null) } finally { d.recycle() }
        }.getOrNull() ?: open().use { BitmapFactory.decodeStream(it) }?.let { all -> Bitmap.createBitmap(all, 0, 0, minOf(s.w, all.width), minOf(s.h, all.height)).also { c -> if (c !== all) all.recycle() } }
        b?.also { it.prepareToDraw(); cache.put(s.path, it) }
    }.getOrNull()
    fun trim() = cache.evictAll()
}
