package com.risha.studio

import com.risha.studio.export.Denoise
import org.junit.Assert.*
import org.junit.Test
import kotlin.math.*

class DenoiseTest {
    private fun power(x: ShortArray, from: Int, to: Int) = (from until to).sumOf { x[it].toDouble() * x[it] } / (to - from)

    @Test fun removesSteadyNoiseAndKeepsTheVoice() {
        val rate = 44100; val r = java.util.Random(7)
        // ثانيتين ضوضاء، ونغمة (بدل الكلام) بنص الثانية الثانية
        val noise = ShortArray(rate * 2) { (r.nextGaussian() * 600).toInt().toShort() }
        val tone = ShortArray(rate * 2) { if (it in rate until rate * 3 / 2) (8000 * sin(2 * PI * 440 * it / rate)).toInt().toShort() else 0 }
        val mix = ShortArray(noise.size) { (noise[it] + tone[it]).toShort() }
        val out = Denoise.clean(mix)
        assertEquals(mix.size, out.size)
        val drop = 10 * log10(power(mix, 0, rate / 2) / power(out, 0, rate / 2))
        val diff = ShortArray(out.size) { (out[it] - tone[it]).toShort() }
        val snrBefore = 10 * log10(power(tone, rate + 2000, rate * 3 / 2 - 2000) / power(noise, rate + 2000, rate * 3 / 2 - 2000))
        val snrAfter = 10 * log10(power(tone, rate + 2000, rate * 3 / 2 - 2000) / power(diff, rate + 2000, rate * 3 / 2 - 2000))
        val kept = 10 * log10(power(out, rate + 2000, rate * 3 / 2 - 2000) / power(tone, rate + 2000, rate * 3 / 2 - 2000))
        println("DENOISE drop=%.1f snr %.1f->%.1f kept=%.2f".format(drop, snrBefore, snrAfter, kept))
        assertTrue("drop $drop", drop > 12)
        assertTrue("snr $snrBefore -> $snrAfter", snrAfter > snrBefore + 6)
        assertTrue("level $kept", abs(kept) < 1)
    }

    @Test fun silenceAndShortClipsAreLeftAlone() {
        val s = ShortArray(10_000); assertArrayEquals(s, Denoise.clean(s))
        val t = ShortArray(100) { it.toShort() }; assertArrayEquals(t, Denoise.clean(t))
    }
}
