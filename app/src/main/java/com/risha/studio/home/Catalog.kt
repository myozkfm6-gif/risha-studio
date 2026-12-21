package com.risha.studio.home

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import org.json.JSONArray

/** مشروع جاهز من الكتالوج: شخصية بعظامها + خلفية + حركة، يتركّب بمحرك ريشة عند الفتح (nCompose). */
data class Ready(val n: Int, val title: String, val ch: String, val bg: String, val recipe: String)

object Catalog {
    @Volatile var items: List<Ready> = emptyList(); private set

    fun ensure(ctx: Context): List<Ready> {
        if (items.isNotEmpty()) return items
        items = runCatching {
            val a = JSONArray(ctx.assets.open("catalog/catalog.json").bufferedReader().readText())
            (0 until a.length()).map { i ->
                val o = a.getJSONObject(i)
                Ready(o.getInt("n"), o.getString("title"), o.getString("ch"), o.getString("bg"), o.getJSONObject("recipe").toString())
            }
        }.getOrDefault(emptyList())
        return items
    }

    fun thumb(ctx: Context, r: Ready): Bitmap? = runCatching { ctx.assets.open("catalog/thumbs/${r.n}.jpg").use { BitmapFactory.decodeStream(it) } }.getOrNull()

    /** يركّب المشروع (خلفية + شخصية + حركة) ويضيفه لمشاريعي برقم جديد، ويرجعه مفتوح. */
    fun create(ctx: Context, store: ProjectStore, r: Ready): Project {
        Native.load()
        val bg = ctx.assets.open("examples/${r.bg}").use { it.readBytes() }
        val ch = ctx.assets.open("examples/${r.ch}").use { it.readBytes() }
        val bytes = Native.nCompose(bg, ch, r.recipe)
        if (bytes.isEmpty()) error(Native.nLastError().ifBlank { "تعذّر تركيب المشروع" })
        val (p, _) = store.import(bytes, r.title)
        store.writeThumb(p)
        return p
    }
}
