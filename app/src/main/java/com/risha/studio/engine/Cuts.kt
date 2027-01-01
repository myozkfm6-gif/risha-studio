package com.risha.studio.engine

import android.graphics.Bitmap
import java.lang.ref.WeakReference

/**
 * قائمة الرسم مقطعة طبقات: وين تبدي وتنتهي كل طبقة، وحدودها، وهل بيها مؤثرات.
 * منها نعرف شنو تغير بين إطارين (نقارن الأرقام نفسها، فما يصير غلط)، وشنو برا الشاشة وما يحتاج ينرسم.
 */
class Cuts private constructor(val list: FloatArray, val count: Int, val start: IntArray, val items: IntArray, val box: FloatArray, val fx: BooleanArray, val images: Array<LongArray?>) {
    fun end(k: Int) = if (k + 1 < count) start[k + 1] else list.size

    /** هل الطبقة k ممكن يبين منها شي داخل المستطيل (بإحداثيات المشهد). المؤثرات تنتشر، فما نستثنيها. */
    fun touches(k: Int, l: Float, t: Float, r: Float, b: Float): Boolean =
        fx[k] || (box[k * 4] <= r && box[k * 4 + 2] >= l && box[k * 4 + 1] <= b && box[k * 4 + 3] >= t)

    /** رقم الطبقة الي تبدي بهذا الموضع، أو -1. */
    fun at(i: Int): Int = java.util.Arrays.binarySearch(start, 0, count, i).let { if (it >= 0) it else -1 }

    /** بصمة الصور المستعملة بالطبقة: إذا الصورة تبدلت أو انرسم عليها تتغير. */
    fun pictures(k: Int, bitmap: (Long) -> Bitmap?): Long {
        val ids = images[k] ?: return 0
        var h = 17L
        for (id in ids) { val b = bitmap(id); h = h * 1000003 + id; h = h * 1000003 + (if (b == null || b.isRecycled) -1 else System.identityHashCode(b).toLong() * 31 + b.generationId) }
        return h
    }

    fun hash(k: Int): Long {
        var h = -0x61c8864680b583ebL
        for (i in start[k] until end(k)) { h = (h xor list[i].toRawBits().toLong()) * -0x4b47d0c55f0b6d4bL; h = h xor (h ushr 29) }
        return h
    }

    private fun same(k: Int, o: Cuts, j: Int): Boolean {
        val a = start[k]; val n = end(k) - a; val b = o.start[j]
        if (o.end(j) - b != n) return false
        for (i in 0 until n) if (list[a + i].toRawBits() != o.list[b + i].toRawBits()) return false
        return true
    }

    /**
     * مستطيلات الطبقات الي تغيرت عن [old] بإحداثيات المشهد (كل 4 أرقام واحد): فارغ = ماكو فرق، null = لازم ينرسم كلشي.
     * [pics] و[oldPics] بصمات الصور لكل طبقة.
     */
    fun changed(old: Cuts, pics: LongArray, oldPics: LongArray): FloatArray? {
        fun eq(k: Int, j: Int) = pics[k] == oldPics[j] && same(k, old, j)
        var head = 0; val n = minOf(count, old.count)
        while (head < n && eq(head, head)) head++
        var tail = 0
        while (tail < n - head && eq(count - 1 - tail, old.count - 1 - tail)) tail++
        var r = FloatArray(32); var m = 0
        fun add(c: Cuts, k: Int): Boolean {
            if (c.fx[k]) return false
            val b = k * 4; if (c.box[b + 2] < c.box[b]) return true
            if (m + 4 > r.size) r = r.copyOf(r.size * 2)
            for (q in 0..3) r[m + q] = c.box[b + q]; m += 4; return true
        }
        // نفس عدد الطبقات: نقارن وحدة بوحدة، حتى يبقى الواگف واگف
        if (count == old.count) { for (k in head until count - tail) if (!eq(k, k) && !(add(this, k) && add(old, k))) return null }
        else { for (k in head until count - tail) if (!add(this, k)) return null; for (k in head until old.count - tail) if (!add(old, k)) return null }
        return r.copyOf(m)
    }

    companion object {
        private val recent = ArrayDeque<WeakReference<Cuts>>()

        /** التقطيع ينحسب مرة وحدة لكل قائمة. null = بيها شي ما نعرفه، فترتسم مثل قبل. */
        fun of(l: FloatArray): Cuts? {
            synchronized(recent) { recent.forEach { w -> w.get()?.let { if (it.list === l) return it } } }
            val c = parse(l) ?: return null
            synchronized(recent) { recent.addFirst(WeakReference(c)); while (recent.size > 12) recent.removeLast() }
            return c
        }

        private fun parse(l: FloatArray): Cuts? {
            var cap = 64; var start = IntArray(cap); var items = IntArray(cap); var box = FloatArray(cap * 4); var fx = BooleanArray(cap); var images = arrayOfNulls<LongArray>(cap)
            var n = 0; var i = 1; var pad = 0f
            fun open(at: Int) {
                if (n == cap) { cap *= 2; start = start.copyOf(cap); items = items.copyOf(cap); box = box.copyOf(cap * 4); fx = fx.copyOf(cap); images = images.copyOf(cap) }
                start[n] = at; box[n * 4] = Float.MAX_VALUE; box[n * 4 + 1] = Float.MAX_VALUE; box[n * 4 + 2] = -Float.MAX_VALUE; box[n * 4 + 3] = -Float.MAX_VALUE; n++
            }
            fun point(x: Float, y: Float) { val b = (n - 1) * 4; if (x - pad < box[b]) box[b] = x - pad; if (y - pad < box[b + 1]) box[b + 1] = y - pad; if (x + pad > box[b + 2]) box[b + 2] = x + pad; if (y + pad > box[b + 3]) box[b + 3] = y + pad }
            fun image(id: Long) { images[n - 1] = (images[n - 1] ?: LongArray(0)) + id }
            try {
                while (i < l.size) {
                    val kind = l[i].toInt()
                    if (kind == 2 || n == 0) open(i)
                    items[n - 1]++
                    when (kind) {
                        0 -> { val c = l[i + 7].toInt(); var k = i + 8; val e = k + c * 2; while (k < e) { val x = l[k]; val y = l[k + 1]; if (x.isNaN() || y.isNaN()) return null; point(x, y); k += 2 }; pad = 0f; i = e }
                        1 -> { image(l[i + 2].toLong()); val w = l[i + 7]; val h = l[i + 8]
                            for (q in 0..3) { val x = if (q and 1 == 0) 0f else w; val y = if (q and 2 == 0) 0f else h; point(l[i + 9] * x + l[i + 11] * y + l[i + 13], l[i + 10] * x + l[i + 12] * y + l[i + 14]) }; i += 15 }
                        2 -> i += 4
                        3 -> { var k = i + 4; repeat(l[i + 3].toInt()) { k += 1 + l[k].toInt() * 2 }; i = k }
                        4 -> { fx[n - 1] = true; i += 2 + l[i + 1].toInt() * 7 }
                        5 -> i += 8
                        6 -> { image(l[i + 2].toLong()); val c = (l[i + 9].toInt() + 1) * (l[i + 10].toInt() + 1); var k = i + 11; repeat(c) { point(l[k], l[k + 1]); k += 2 }; i = k }
                        7 -> i += 2 + l[i + 1].toInt() * 3
                        8 -> i += 2
                        9 -> { pad = l[i + 1].coerceAtLeast(0f) * 4f + 2f; i += 7 }
                        else -> return null
                    }
                }
            } catch (e: IndexOutOfBoundsException) { return null }
            return Cuts(l, n, start, items, box, fx, images)
        }
    }
}
