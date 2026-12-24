package com.risha.studio.perform

import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.sqrt

/** يحول الصوت لفتحة فم: شكد عالي (نسبة لصوتك إنت ولضوضاء مكانك) وشكد حاد (س، ش، إي = فم عريض). */
class VoiceMeter(private val rate: Int) {
    private var floor = -50f
    private var top = -22f
    private var heard = 0f

    /** قطعة صوت قصيرة (10–40 ملي ثانية) ← [الفتحة، الحدة] من 0 لـ1. */
    fun feed(pcm: ShortArray, n: Int): FloatArray {
        if (n < 8) return floatArrayOf(0f, 0.4f)
        var e = 0.0; var hi = 0.0; var low = 0f; var mean = 0f
        for (i in 0 until n) mean += pcm[i]
        mean /= n
        // فلتر بسيط يفصل فوگ 2kHz: نسبته من الطاقة = الحدة
        val a = 1f - kotlin.math.exp(-2f * Math.PI.toFloat() * 2000f / rate)
        low = pcm[0] - mean
        for (i in 0 until n) { val x = pcm[i] - mean; low += (x - low) * a; e += x * x; val h = x - low; hi += h * h }
        val db = (20 * log10(sqrt(e / n) / 32768.0 + 1e-6)).toFloat()
        val dt = n.toFloat() / rate
        // الضوضاء ترتفع ببطء وتنزل بسرعة، والقمة بالعكس: تتأقلم ويا أي مايك ومكان
        floor += (db - floor) * (if (db < floor) 6f else 0.15f) * dt.coerceAtMost(0.1f)
        floor = floor.coerceIn(-75f, -28f)
        if (db > floor + 14f) { top += (db - top) * (if (db > top) 8f else 0.4f) * dt.coerceAtMost(0.1f); heard += dt }
        top = maxOf(top, floor + 16f)
        val gate = floor + (top - floor) * 0.28f
        val open = ((db - gate) / (top - gate)).coerceIn(0f, 1f)
        val bright = (sqrt(hi / (e + 1.0)).toFloat() * 1.5f).coerceIn(0f, 1f)
        return floatArrayOf(sqrt(open), bright)
    }

    /** صوتك مسموع فعلاً (مو المايك مسكّر). */
    val works get() = heard > 0.15f

    companion object {
        /** ملف WAV (قناة وحدة، 16 بت). */
        fun wav(pcm: ShortArray, n: Int, rate: Int): ByteArray {
            val b = java.nio.ByteBuffer.allocate(44 + n * 2).order(java.nio.ByteOrder.LITTLE_ENDIAN)
            b.put("RIFF".toByteArray()).putInt(36 + n * 2).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(rate).putInt(rate * 2).putShort(2).putShort(16)
            b.put("data".toByteArray()).putInt(n * 2)
            for (i in 0 until n) b.putShort(pcm[i])
            return b.array()
        }
        /** يعلي الصوت الواطي بدون ما يكرع. */
        fun loud(pcm: ShortArray, n: Int) {
            var m = 1; for (i in 0 until n) m = maxOf(m, abs(pcm[i].toInt()))
            val k = (28000f / m).coerceIn(1f, 6f)
            if (k > 1.05f) for (i in 0 until n) pcm[i] = (pcm[i] * k).toInt().coerceIn(-32768, 32767).toShort()
        }
    }
}
