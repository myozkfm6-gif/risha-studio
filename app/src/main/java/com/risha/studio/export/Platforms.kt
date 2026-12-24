package com.risha.studio.export

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import org.json.JSONArray

/** منصات النشر ومقاساتها المطلوبة. */
enum class Platform(val label: String, val sizes: List<Size>) {
    YouTube("يوتيوب", listOf(Size("فيديو 16:9", 1920, 1080), Size("شورتس 9:16", 1080, 1920), Size("فيديو 4K", 3840, 2160))),
    TikTok("تيك توك", listOf(Size("فيديو 9:16", 1080, 1920))),
    Instagram("انستغرام", listOf(Size("ريلز وستوري 9:16", 1080, 1920), Size("منشور 4:5", 1080, 1350), Size("مربع 1:1", 1080, 1080))),
    Facebook("فيسبوك", listOf(Size("ريلز 9:16", 1080, 1920), Size("منشور 4:5", 1080, 1350), Size("فيديو 16:9", 1920, 1080))),
    X("إكس (تويتر)", listOf(Size("فيديو 16:9", 1920, 1080), Size("مربع 1:1", 1080, 1080), Size("طولي 9:16", 1080, 1920)));

    data class Size(val label: String, val w: Int, val h: Int)
}

/** كادر بمقاس ثاني. fill = يملي الشاشة ويلحق الشخصية، وإلا المشهد كامل والفراغ خلفية مغبشة. */
data class Reframe(val w: Int, val h: Int, val fill: Boolean)

/** يرسم إطارات المشروع بمقاس المنصة مباشرة (فكتور حاد، بدون صورة كبيرة بالوسط تاكل الذاكرة). */
class Framer(private val p: Project, private val to: Reframe, val w: Int, val h: Int) {
    private val r = Renderer()
    private val s = p.summary
    private val path: JSONArray? = if (to.fill) p.query("reframe", obj("width" to w, "height" to h)) as? JSONArray else null
    private val smooth = Paint(Paint.FILTER_BITMAP_FLAG)

    fun frame(i: Int): Bitmap {
        val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(out); c.drawColor(s.background)
        val fillK = maxOf(w / s.width.toFloat(), h / s.height.toFloat())
        val fitK = minOf(w / s.width.toFloat(), h / s.height.toFloat())
        val k = if (to.fill) fillK else fitK
        var x = (w - s.width * k) / 2; var y = (h - s.height * k) / 2
        path?.optJSONArray(i.coerceAtMost(path.length() - 1))?.let { a ->
            x = (w / 2f - a.getDouble(0).toFloat() * k).coerceIn(minOf(w - s.width * k, 0f), 0f)
            y = (h / 2f - a.getDouble(1).toFloat() * k).coerceIn(minOf(h - s.height * k, 0f), 0f)
        }
        if (!to.fill && fillK > fitK * 1.005f) {
            // نفس الإطار صغير كلش وممدود = غباش ناعم ورخيص حتى على الأجهزة الضعيفة
            val tiny = r.renderFrame(p, i.toFloat(), 24f / minOf(s.width, s.height))
            val bw = s.width * fillK * 1.1f; val bh = s.height * fillK * 1.1f
            c.drawBitmap(tiny, null, RectF((w - bw) / 2, (h - bh) / 2, (w + bw) / 2, (h + bh) / 2), smooth); tiny.recycle()
            c.drawColor(0x40000000)
        }
        c.save(); c.translate(x, y); c.clipRect(0f, 0f, s.width * k, s.height * k); c.drawColor(s.background); c.scale(k, k)
        r.draw(c, p.drawList(i.toFloat()), p::bitmap); c.restore()
        return out
    }
}
