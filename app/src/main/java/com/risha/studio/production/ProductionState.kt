package com.risha.studio.production

import android.content.Context
import androidx.compose.runtime.*
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioClip
import com.risha.studio.export.AudioMix
import com.risha.studio.workspace.WorkState
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.roundToInt

/** شخصية بالمشهد. */
data class Rig(val root: Long, val name: String, val bones: List<Long>, val layers: List<Long>, val hidden: Boolean, val locked: Boolean)

internal fun parseRigs(a: JSONArray): List<Rig> = (0 until a.length()).map { i ->
    val o = a.getJSONObject(i)
    fun ids(k: String) = o.getJSONArray(k).let { x -> List(x.length()) { x.getLong(it) } }
    Rig(o.getLong("root"), o.getString("name"), ids("bones"), ids("layers"), o.optBoolean("hidden"), o.optBoolean("locked"))
}

/** حالة قسم «تحريك وإنتاج». */
class ProductionState {
    var rigs by mutableStateOf(listOf<Rig>())
    var rigRoot by mutableStateOf<Long?>(null)
    val rig: Rig? get() = rigs.firstOrNull { it.root == rigRoot }

    var clips by mutableStateOf(listOf<AudioClip>())
    /** معاينة أثناء سحب مقطع (قبل ما ينحفظ). */
    var drag by mutableStateOf<List<AudioClip>?>(null)
    var clipId by mutableStateOf<Long?>(null)
    val clip: AudioClip? get() = clips.firstOrNull { it.id == clipId }

    var pxFrame by mutableFloatStateOf(9f)
    var scroll by mutableFloatStateOf(0f)
    var width by mutableIntStateOf(0)

    /** ترتيب مكان العصي بالسحب. */
    var arrange by mutableStateOf(false)
    var recording by mutableStateOf(false)
    var light by mutableStateOf(true)
    var imageId by mutableStateOf<Long?>(null)
    var busy by mutableStateOf<String?>(null)

    private val waves = mutableStateMapOf<Long, FloatArray>()
    private val lengths = mutableStateMapOf<Long, Float>()

    fun seconds(asset: Long): Float = lengths[asset] ?: 1f
    fun wave(asset: Long): FloatArray? = waves[asset]
    fun length(c: AudioClip, fps: Int): Float = c.frames(seconds(c.asset), fps)

    /** يلزق على رأس التشغيل وحواف المقاطع الثانية إذا قريب. */
    fun snap(st: WorkState, frame: Float): Float {
        val near = 8f / pxFrame
        val fps = st.project.summary.fps
        val marks = listOf(0f, st.frame.toFloat()) + clips.filter { it.id != clipId }.flatMap { listOf(it.start, it.start + length(it, fps)) }
        val best = marks.minByOrNull { abs(it - frame) }
        return if (best != null && abs(best - frame) <= near) best else frame.roundToInt().toFloat()
    }

    fun reload(st: WorkState) {
        rigs = runCatching { parseRigs(st.project.query("rigs", JSONObject()) as JSONArray) }.getOrDefault(emptyList())
        clips = runCatching { AudioMix.clips(st.project) }.getOrDefault(emptyList())
        if (rig == null) rigRoot = rigs.firstOrNull()?.root
        if (clip == null) clipId = null
    }

    fun setClips(st: WorkState, list: List<AudioClip>) {
        st.run { AudioMix.set(st.project, list) }
        st.audioRev++
        reload(st)
    }

    /** يفك الملفات الي بعدها ما انقرت (يتنادى بخيط خلفي). */
    fun loadWaves(ctx: Context, st: WorkState, list: List<AudioClip>) {
        for (asset in list.map { it.asset }.distinct()) {
            if (asset in lengths) continue
            val pcm = runCatching { AudioMix.pcm(ctx, st.project, asset) }.getOrNull() ?: continue
            waves[asset] = waveOf(pcm)
            lengths[asset] = pcm.size.toFloat() / AudioMix.RATE
        }
    }

    /** الإطارات الي بيها مفاتيح للشخصية المختارة (عظامها وعصيها). */
    fun keyedFrames(st: WorkState): Set<Int> {
        val r = rig
        return runCatching {
            val a = st.project.query("keyed_frames", obj("bones" to JSONArray(r?.bones ?: emptyList<Long>()))) as JSONArray
            (0 until a.length()).map { a.getInt(it) }.toHashSet()
        }.getOrDefault(emptySet<Int>())
    }

    companion object {
        /** عينات الموجة بالثانية. */
        const val WAVE_HZ = 100

        /** أعلى قيمة بكل ١٠ ملي ثانية، مطبّعة. */
        fun waveOf(pcm: ShortArray): FloatArray {
            val per = AudioMix.RATE / WAVE_HZ
            val out = FloatArray(pcm.size / per) { i -> var m = 0; var k = i * per; while (k < (i + 1) * per) { m = maxOf(m, abs(pcm[k].toInt())); k += 3 }; m / 32768f }
            val top = out.maxOrNull() ?: 0f
            if (top > 0.01f) for (i in out.indices) out[i] /= top
            return out
        }
    }
}
