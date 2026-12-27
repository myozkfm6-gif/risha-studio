package com.risha.studio

import com.risha.studio.engine.Project
import com.risha.studio.export.AudioMix
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import kotlin.math.PI
import kotlin.math.sin

/** مزامنة الشفاه من الصوت وحده: حدّة الصوت تنقاس صح، ورسومات فم توني تتبدّل وياه. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class LipSyncTest {
    private fun tone(hz: Int) = ShortArray(AudioMix.RATE) { (sin(2 * PI * hz * it / AudioMix.RATE) * 12000).toInt().toShort() }

    @Test fun soundAloneMovesTheDrawnMouth() {
        assertEquals(0.04f, AudioMix.brightness(tone(200), 24, 0f)[5], 0.01f)
        assertEquals(0.6f, AudioMix.brightness(tone(3000), 24, 0f)[5], 0.02f)
        val (p, _) = Project.openBytes(RuntimeEnvironment.getApplication().assets.open("examples/set_moho_tony.risha").readBytes(), null)
        val amps = List(48) { if (it % 12 < 3) 0.0 else 0.9 }; val bright = List(48) { if (it % 24 < 12) 0.05 else 0.2 }
        val r = p.call("speak", JSONObject().put("amps", JSONArray(amps)).put("bright", JSONArray(bright)).put("start", 0)) as JSONObject
        println("LIP $r")
        assertTrue(r.getInt("keys") > 4)
        assertTrue(r.getJSONArray("mouths").length() > 0)
    }
}
