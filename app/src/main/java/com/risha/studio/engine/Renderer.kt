package com.risha.studio.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF

/**
 * يرسم قائمة الرسم التي تحسبها النواة على Canvas أندرويد. نفس الدالة للمعاينة (Canvas مسرَّع بالـGPU من النظام)
 * وللتصدير (Canvas على Bitmap) حتى تتطابق النتيجة.
 */
class Renderer {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val img = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val layerPaint = Paint()
    private val path = Path()
    private val m = Matrix()
    private val src = Rect()
    private val dst = RectF()
    private val mv = FloatArray(9)

    private fun xfer(code: Float): PorterDuffXfermode? = when (code.toInt()) {
        1 -> PorterDuffXfermode(PorterDuff.Mode.MULTIPLY)
        2 -> PorterDuffXfermode(PorterDuff.Mode.SCREEN)
        3 -> PorterDuffXfermode(PorterDuff.Mode.ADD)
        else -> null
    }

    /**
     * @param tint لون يستبدل ألوان الخطوط (لطبقات البصل)، 0 بدون.
     * @param alphaMul شفافية إضافية (للبصل).
     */
    fun draw(canvas: Canvas, list: FloatArray, bitmap: (Long) -> Bitmap?, tint: Int = 0, alphaMul: Float = 1f) {
        if (list.isEmpty()) return
        val n = list[0].toInt()
        var i = 1
        var saved = -1
        repeat(n) {
            if (i >= list.size) return@repeat
            when (list[i].toInt()) {
                2 -> { // بداية طبقة
                    if (saved >= 0) { canvas.restoreToCount(saved); saved = -1 }
                    val op = list[i + 2] * alphaMul
                    val bl = list[i + 3]
                    if (op < 0.999f || bl != 0f) {
                        layerPaint.alpha = (op.coerceIn(0f, 1f) * 255).toInt()
                        layerPaint.xfermode = xfer(bl)
                        saved = canvas.saveLayer(null, layerPaint)
                    }
                    i += 4
                }
                3 -> { // قناع الطبقة الحالية: نقص الرسم بشكل طبقة ثانية
                    val inv = list[i + 2] > 0.5f
                    val np = list[i + 3].toInt()
                    path.rewind()
                    var k = i + 4
                    repeat(np) {
                        val cnt = list[k].toInt(); k++
                        if (cnt > 0) {
                            path.moveTo(list[k], list[k + 1])
                            for (p in 1 until cnt) path.lineTo(list[k + p * 2], list[k + p * 2 + 1])
                            path.close()
                        }
                        k += cnt * 2
                    }
                    if (saved < 0) saved = canvas.save()
                    if (inv) { if (np > 0) { path.fillType = Path.FillType.INVERSE_WINDING; canvas.clipPath(path) } }
                    else { path.fillType = Path.FillType.WINDING; if (np > 0) canvas.clipPath(path) else canvas.clipRect(0f, 0f, 0f, 0f) }
                    i = k
                }
                0 -> {
                    val color = (list[i + 3].toInt() shl 16) or (list[i + 4].toInt() and 0xFFFF)
                    val a = list[i + 5]
                    val cnt = list[i + 7].toInt()
                    path.rewind()
                    var k = i + 8
                    if (cnt > 0) {
                        path.moveTo(list[k], list[k + 1]); k += 2
                        for (p in 1 until cnt) { path.lineTo(list[k], list[k + 1]); k += 2 }
                        path.close()
                    }
                    path.fillType = Path.FillType.WINDING
                    val base = if (tint != 0) (tint and 0x00FFFFFF) or (color and 0xFF000000.toInt()) else color
                    val ca = ((base ushr 24) and 0xFF) * a
                    fill.color = base
                    fill.alpha = ca.toInt().coerceIn(0, 255)
                    canvas.drawPath(path, fill)
                    i = i + 8 + cnt * 2
                }
                1 -> {
                    val bmp = bitmap(list[i + 2].toLong())
                    if (bmp != null && !bmp.isRecycled) {
                        src.set(list[i + 5].toInt(), list[i + 6].toInt(), (list[i + 5] + list[i + 7]).toInt(), (list[i + 6] + list[i + 8]).toInt())
                        dst.set(0f, 0f, list[i + 7], list[i + 8])
                        val a = list[i + 9]; val b = list[i + 10]; val c = list[i + 11]; val d = list[i + 12]
                        mv[0] = a; mv[1] = c; mv[2] = list[i + 13]
                        mv[3] = b; mv[4] = d; mv[5] = list[i + 14]
                        mv[6] = 0f; mv[7] = 0f; mv[8] = 1f
                        m.setValues(mv)
                        canvas.save()
                        canvas.concat(m)
                        img.alpha = (list[i + 3] * 255).toInt().coerceIn(0, 255)
                        img.colorFilter = if (tint != 0) android.graphics.PorterDuffColorFilter(tint, PorterDuff.Mode.SRC_IN) else null
                        canvas.drawBitmap(bmp, src, dst, img)
                        canvas.restore()
                    }
                    i += 15
                }
                else -> return@repeat
            }
        }
        if (saved >= 0) canvas.restoreToCount(saved)
    }

    /** إطار كامل على Bitmap (للتصدير والصور المصغّرة). */
    fun renderFrame(p: Project, frame: Float, scale: Float = 1f, transparent: Boolean = false): Bitmap {
        val s = p.summary
        val w = (s.width * scale).toInt().coerceAtLeast(1)
        val h = (s.height * scale).toInt().coerceAtLeast(1)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        if (!transparent) c.drawColor(s.background)
        c.scale(scale, scale)
        draw(c, p.drawList(frame), p::bitmap)
        return bmp
    }
}
