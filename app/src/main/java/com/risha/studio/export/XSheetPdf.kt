package com.risha.studio.export

import android.graphics.Paint
import android.graphics.Bitmap
import android.graphics.Canvas
import com.risha.studio.engine.Project
import java.io.File

/** يطبع ورقة التعريض (الإطارات × طبقات الرسم + العلامات) كملف PDF بصفحات A4 (كل صفحة صورة، حتى العربي يطلع مضبوط بكل الأجهزة). */
object XSheetPdf {
    private const val W = 595; private const val H = 842
    fun write(p: Project, markers: Map<Int, String>, out: File): Int {
        val s = p.summary
        val layers = s.layers.filter { it.kind == "draw" }.asReversed().take(10)
        val rowH = 16f; val top = 70f; val perPage = ((H - top - 30) / rowH).toInt()
        val pages = ((s.frames + perPage - 1) / perPage).coerceAtLeast(1)
        val jpegs = ArrayList<Pair<ByteArray, IntArray>>()
        val k = 2f
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 9f; color = 0xFF2B2333.toInt() }
        val head = Paint(text).apply { textSize = 13f; isFakeBoldText = true }
        val line = Paint().apply { color = 0xFF9A93A0.toInt(); strokeWidth = 0.5f }
        val mark = Paint(text).apply { color = 0xFFC62F3C.toInt() }
        val colW = ((W - 60f - 150f) / layers.size.coerceAtLeast(1)).coerceAtMost(70f)
        for (pg in 0 until pages) {
            val bmp = Bitmap.createBitmap((W * k).toInt(), (H * k).toInt(), Bitmap.Config.ARGB_8888)
            val c = Canvas(bmp); c.drawColor(0xFFFFFFFF.toInt()); c.scale(k, k)
            c.drawText("${s.name} — " + com.risha.studio.ui.tr("ورقة التعريض") + " · ${s.fps} fps · ${pg + 1}/$pages", 30f, 34f, head)
            var x = 60f
            layers.forEach { l -> c.drawText(l.name.take(10), x + 3, top - 6, text); x += colW }
            c.drawText(com.risha.studio.ui.tr("ملاحظات"), x + 3, top - 6, text)
            val from = pg * perPage; val to = minOf(s.frames, from + perPage)
            for (f in from until to) {
                val y = top + (f - from) * rowH
                c.drawLine(30f, y, W - 30f, y, line)
                c.drawText("${f + 1}", 34f, y + 12, text)
                var cx = 60f
                layers.forEach { l ->
                    val start = l.cells.firstOrNull { it.frame == f }
                    val active = l.cells.lastOrNull { it.frame <= f }
                    when {
                        start != null -> c.drawText("● ${l.cells.indexOf(start) + 1}", cx + 6, y + 12, text)
                        active != null -> c.drawLine(cx + colW / 2, y, cx + colW / 2, y + rowH, text)
                    }
                    c.drawLine(cx, y, cx, y + rowH, line); cx += colW
                }
                c.drawLine(cx, y, cx, y + rowH, line)
                markers[f]?.let { c.drawText("⚑ " + it.take(28), cx + 4, y + 12, mark) }
            }
            val bo = java.io.ByteArrayOutputStream(); bmp.compress(Bitmap.CompressFormat.JPEG, 88, bo)
            jpegs += bo.toByteArray() to intArrayOf(bmp.width, bmp.height); bmp.recycle()
        }
        out.parentFile?.mkdirs()
        out.writeBytes(pdf(jpegs))
        return pages
    }

    /** PDF بسيط: كل صفحة A4 عليها صورة JPEG وحدة. */
    private fun pdf(pages: List<Pair<ByteArray, IntArray>>): ByteArray {
        val o = java.io.ByteArrayOutputStream(); val offs = ArrayList<Int>()
        fun w(t: String) = o.write(t.toByteArray(Charsets.ISO_8859_1))
        fun obj(body: () -> Unit) { offs += o.size(); w("${offs.size} 0 obj\n"); body(); w("\nendobj\n") }
        w("%PDF-1.4\n")
        val n = pages.size
        obj { w("<< /Type /Catalog /Pages 2 0 R >>") }
        obj { w("<< /Type /Pages /Count $n /Kids [" + (0 until n).joinToString(" ") { "${3 + it * 3} 0 R" } + "] >>") }
        pages.forEachIndexed { i, (jpg, size) ->
            val pg = 3 + i * 3
            obj { w("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 $W $H] /Resources << /XObject << /Im0 ${pg + 1} 0 R >> >> /Contents ${pg + 2} 0 R >>") }
            obj { w("<< /Type /XObject /Subtype /Image /Width ${size[0]} /Height ${size[1]} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${jpg.size} >>\nstream\n"); o.write(jpg); w("\nendstream") }
            val cs = "q $W 0 0 $H 0 0 cm /Im0 Do Q"
            obj { w("<< /Length ${cs.length} >>\nstream\n$cs\nendstream") }
        }
        val xref = o.size()
        w("xref\n0 ${offs.size + 1}\n0000000000 65535 f \n"); offs.forEach { w("%010d 00000 n \n".format(it)) }
        w("trailer\n<< /Size ${offs.size + 1} /Root 1 0 R >>\nstartxref\n$xref\n%%EOF\n")
        return o.toByteArray()
    }
}
