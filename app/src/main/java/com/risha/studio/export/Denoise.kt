package com.risha.studio.export

import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * تنظيف ضوضاء ثابتة (مروحة، تبريد، همس المايك): نتعلم طيف الضوضاء من أهدأ اللحظات
 * ونضعّف كل تردد بقدر ما هو قريب منها. ما يشيل أصوات متغيرة مثل ناس تسولف وراك.
 */
object Denoise {
    private const val N = 1024
    private const val HOP = N / 4

    fun clean(x: ShortArray, strength: Float = 2f, floor: Float = 0.08f): ShortArray {
        if (x.size < N * 4) return x.copyOf()
        val win = FloatArray(N) { (0.5 - 0.5 * cos(2 * Math.PI * it / N)).toFloat() }
        val frames = (x.size + N) / HOP
        val bins = N / 2 + 1
        fun spectrum(f: Int, re: FloatArray, im: FloatArray) {
            val at = f * HOP - (N - HOP)
            for (i in 0 until N) { val j = at + i; re[i] = if (j >= 0 && j < x.size) x[j] * win[i] else 0f; im[i] = 0f }
            fft(re, im, false)
        }
        val re = FloatArray(N); val im = FloatArray(N)
        // الطاقة لكل إطار (بس الإطارات الكاملة) حتى نختار الأهدأ
        val full = (3 until x.size / HOP).toList()
        val energy = full.map { f -> val at = f * HOP - (N - HOP); var e = 0.0; for (i in at until at + N) e += x[i].toDouble() * x[i]; e }
        val quiet = full.indices.filter { energy[it] > 0 }.sortedBy { energy[it] }.let { it.take(max(4, it.size / 10)) }.map { full[it] }
        if (quiet.isEmpty()) return x.copyOf()
        val noise = FloatArray(bins)
        for (f in quiet) { spectrum(f, re, im); for (k in 0 until bins) noise[k] += sqrt(re[k] * re[k] + im[k] * im[k]) / quiet.size }
        val out = FloatArray(x.size)
        val last = FloatArray(bins) { 1f }
        val g = FloatArray(bins)
        for (f in 0 until frames) {
            spectrum(f, re, im)
            for (k in 0 until bins) {
                val m = sqrt(re[k] * re[k] + im[k] * im[k])
                val want = if (m <= 0f) floor else max(floor, 1f - strength * noise[k] / m)
                // يفتح بسرعة ويسد بهدوء، حتى ما يطلع صوت «خرير»
                last[k] = if (want > last[k]) want else last[k] * 0.5f + want * 0.5f
            }
            for (k in 0 until bins) g[k] = (last[max(0, k - 1)] + last[k] + last[minOf(bins - 1, k + 1)]) / 3
            for (k in 0 until bins) { re[k] *= g[k]; im[k] *= g[k]; if (k in 1 until N / 2) { re[N - k] *= g[k]; im[N - k] *= g[k] } }
            fft(re, im, true)
            val at = f * HOP - (N - HOP)
            // نافذة هان مرتين بتداخل ٤ مجموعها 1.5
            for (i in 0 until N) { val j = at + i; if (j >= 0 && j < x.size) out[j] += re[i] * win[i] / 1.5f }
        }
        return ShortArray(x.size) { out[it].toInt().coerceIn(-32768, 32767).toShort() }
    }

    private fun fft(re: FloatArray, im: FloatArray, inverse: Boolean) {
        val n = re.size
        var j = 0
        for (i in 1 until n) {
            var bit = n shr 1
            while (j and bit != 0) { j = j xor bit; bit = bit shr 1 }
            j = j or bit
            if (i < j) { var t = re[i]; re[i] = re[j]; re[j] = t; t = im[i]; im[i] = im[j]; im[j] = t }
        }
        var len = 2
        while (len <= n) {
            val a = 2 * Math.PI / len * if (inverse) 1 else -1
            val wr = cos(a).toFloat(); val wi = sin(a).toFloat()
            for (i in 0 until n step len) {
                var cr = 1f; var ci = 0f
                for (k in 0 until len / 2) {
                    val p = i + k; val q = p + len / 2
                    val vr = re[q] * cr - im[q] * ci; val vi = re[q] * ci + im[q] * cr
                    re[q] = re[p] - vr; im[q] = im[p] - vi; re[p] += vr; im[p] += vi
                    val t = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = t
                }
            }
            len = len shl 1
        }
        if (inverse) for (i in 0 until n) { re[i] /= n; im[i] /= n }
    }

    /** WAV أحادي 16-بت. */
    fun wav(pcm: ShortArray, rate: Int): ByteArray {
        val b = java.nio.ByteBuffer.allocate(44 + pcm.size * 2).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        b.put("RIFF".toByteArray()).putInt(36 + pcm.size * 2).put("WAVEfmt ".toByteArray()).putInt(16)
        b.putShort(1).putShort(1).putInt(rate).putInt(rate * 2).putShort(2).putShort(16)
        b.put("data".toByteArray()).putInt(pcm.size * 2)
        pcm.forEach { b.putShort(it) }
        return b.array()
    }
}
