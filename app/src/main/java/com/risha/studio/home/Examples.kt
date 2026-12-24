package com.risha.studio.home

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONArray

data class Example(val file: String, val title: String, val kind: String, val credit: String, val license: String, val thumb: String, val group: String = "", val dir: String = "examples")

/** أمثلة مرفقة داخل التطبيق (assets/examples): مشاريع .risha حقيقية مستوردة من أصول مرخّصة. */
object Examples {
    @Volatile var items: List<Example> = emptyList(); private set

    fun ensureIndex(ctx: Context): List<Example> {
        if (items.isNotEmpty()) return items
        // examples: الي نكدر ننشرها. examples_private: شخصيات صاحب ريشة الخاصة، موجودة بنسخته بس (مو بنسخة السوق)
        items = load(ctx, "examples_private") + load(ctx, "examples")
        return items
    }

    private fun load(ctx: Context, dir: String): List<Example> = runCatching {
            val a = JSONArray(ctx.assets.open("$dir/index.json").bufferedReader().readText())
            (0 until a.length()).map { i ->
                val o = a.getJSONObject(i)
                Example(o.getString("file"), o.getString("title"), o.optString("kind"), o.optString("credit"), o.optString("license"), o.optString("thumb"), o.optString("group").ifBlank { when (o.optString("kind")) { "scene" -> "أماكن"; else -> "شخصيات بالعظام" } }, dir)
            }
    }.getOrDefault(emptyList())

    fun bytes(ctx: Context, e: Example): ByteArray = ctx.assets.open("${e.dir}/${e.file}").use { it.readBytes() }
    /** صورة مصغّرة مرسومة بالمحرك نفسه من منتصف المثال، تُحفظ في الذاكرة المؤقتة. */
    fun thumb(ctx: Context, e: Example): Bitmap? = runCatching {
        if (e.thumb.isNotBlank()) runCatching { ctx.assets.open("${e.dir}/${e.thumb}").use { BitmapFactory.decodeStream(it) } }.getOrNull()?.let { return@runCatching it }
        val f = java.io.File(ctx.cacheDir, "ex_thumbs/${e.file}.png")
        if (f.isFile) return@runCatching BitmapFactory.decodeFile(f.absolutePath)
        val (p, _) = com.risha.studio.engine.Project.openBytes(bytes(ctx, e), null)
        try {
            val s = p.summary
            val b = com.risha.studio.engine.Renderer().renderFrame(p, (s.frames / 3).toFloat(), (320f / maxOf(s.width, s.height)).coerceAtMost(1f))
            f.parentFile?.mkdirs(); f.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) }
            b
        } finally { p.close() }
    }.getOrNull()
}
