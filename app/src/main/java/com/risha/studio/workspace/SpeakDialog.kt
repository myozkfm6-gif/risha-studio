package com.risha.studio.workspace

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.export.AudioClip
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioMix
import com.risha.studio.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

/** فم يكدر يحچي: طبقة تبديل وأي رسمة لكل صوت. */
data class SpeakMouth(val id: Long, val name: String, val named: Boolean, val shapes: Map<String, String>)

fun WorkState.speakMouths(): List<SpeakMouth> = runCatching {
    val a = project.query("speech_mouths", JSONObject()) as JSONArray
    (0 until a.length()).map(a::getJSONObject).map { o ->
        val s = o.getJSONObject("shapes")
        SpeakMouth(o.getLong("id"), o.getString("name"), o.getBoolean("named"), s.keys().asSequence().associateWith { s.getString(it) })
    }
}.getOrDefault(emptyList())

/** يحوّل الكلام لحركة فم من الإطار الحالي. بصوت: التوقيت يتبع التسجيل. */
fun WorkState.speak(text: String, mouth: Long?, bone: Long?, seconds: Float?, amps: FloatArray?, start: Int) = run {
    val a = obj("text" to text, "start" to start)
    if (bone != null) a.put("bone", bone) else if (mouth != null) a.put("switch", mouth)
    if (amps != null) a.put("amps", JSONArray(amps.map { it.toDouble() }))
    else if (seconds != null) a.put("end", start + (seconds * project.summary.fps).roundToInt().coerceAtLeast(2))
    val r = project.call("speak", a) as JSONObject
    message = "صارت تحچي: ${r.getInt("keys")} شكل فم، من إطار ${r.getInt("start") + 1} إلى ${r.getInt("end") + 1}"
}

private val SOUNDS = listOf("open" to "آ", "e" to "إي", "o" to "أو", "u" to "و", "closed" to "ب/م", "f" to "ف", "l" to "ل", "etc" to "س/ت")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SpeakDialog(st: WorkState, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val mouths = remember(st.tick) { st.speakMouths() }
    val clips = remember(st.tick, st.audioRev) { runCatching { AudioMix.clips(st.project) }.getOrDefault(emptyList()) }
    val jaw = st.selBone?.let { id -> st.project.summary.bones.firstOrNull { it.id == id } }
    var text by remember { mutableStateOf("") }
    var pick by remember { mutableStateOf<Long?>(null) }
    var useBone by remember { mutableStateOf(mouths.isEmpty() && jaw != null) }
    var secs by remember { mutableFloatStateOf(0f) }
    var clip by remember { mutableStateOf<AudioClip?>(null) }
    val env by produceState<FloatArray?>(null, clip) {
        value = null
        clip?.let { c -> value = withContext(Dispatchers.IO) { runCatching { AudioMix.clipEnvelope(ctx, st.project, c) }.getOrNull() } }
    }
    val ready = text.isNotBlank() && (useBone && jaw != null || !useBone && mouths.isNotEmpty()) && (clip == null || env != null)
    AlertDialog(onDismissRequest = onDismiss, title = { Text("خلّي الشخصية تحچي", fontWeight = FontWeight.Bold) },
        confirmButton = { Button({
            st.speak(text, pick, if (useBone) jaw?.id else null, secs.takeIf { it > 0f }, env, clip?.start?.roundToInt() ?: st.frame)
            onDismiss()
        }, enabled = ready) { Text("حرّك الفم") } },
        dismissButton = { TextButton(onDismiss) { Text("إلغاء") } },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(text, { text = it }, Modifier.fillMaxWidth(), label = { Text("اكتب الكلام (عربي أو إنكليزي)") }, minLines = 2, maxLines = 4)
                if (mouths.isEmpty() && jaw == null) Text("ماكو أشكال فم بهالشخصية. اختار عظمة الفك من اللوحة وارجع، والفك ينفتح وينسد ويا الكلام.", fontSize = 12.sp, color = Brand.RoosterRed)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (mouths.isNotEmpty()) FilterChip(!useBone && pick == null, { useBone = false; pick = null }, { Text(if (mouths.size > 1) "كل الأفواه (${mouths.size})" else ArNames.ar(mouths[0].name)) })
                    if (mouths.size > 1) mouths.forEach { m -> FilterChip(!useBone && pick == m.id, { useBone = false; pick = m.id }, { Text(ArNames.ar(m.name)) }) }
                    if (jaw != null) FilterChip(useBone, { useBone = true }, { Text("عظمة: ${ArNames.ar(jaw.name)}") })
                }
                val shown = mouths.firstOrNull { it.id == pick } ?: mouths.firstOrNull()
                if (!useBone && shown != null) {
                    if (!shown.named) Text("أسماء الأفواه ما تدل على الأصوات، فاختارينا حسب انفتاح الرسمة.", fontSize = 11.sp, color = panelMuted())
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        SOUNDS.forEach { (k, ar) -> shown.shapes[k]?.let { Text("$ar ← $it", fontSize = 11.sp, color = panelMuted()) } }
                    }
                }
                if (clips.isNotEmpty()) {
                    Text("التوقيت", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(clip == null, { clip = null }, { Text("بدون صوت") })
                        clips.forEach { c -> FilterChip(clip?.id == c.id, { clip = c }, { Text("ويا: ${c.name}", maxLines = 1) }) }
                    }
                }
                if (clip == null) {
                    Text(if (secs <= 0f) "المدة: طبيعية حسب طول الكلام" else "المدة: ${"%.1f".format(secs)} ثانية", fontSize = 12.sp)
                    Slider(secs, { secs = if (it < 0.3f) 0f else it }, valueRange = 0f..15f)
                    Text("يبدي من الإطار ${st.frame + 1}", fontSize = 11.sp, color = panelMuted())
                } else Text("الفم ينسد وقت السكوت بالتسجيل. اكتب نفس الكلام المسجل.", fontSize = 11.sp, color = panelMuted())
            }
        })
}

/** هل بالمشروع هياكل مكررة (شخصية بعدة زوايا، كل زاوية بعظامها وبنفس الأسماء)؟ */
fun WorkState.hasTwins(): Boolean = project.summary.bones.groupingBy { it.name.trim() }.eachCount().count { it.key.isNotEmpty() && it.value > 1 } >= 5

fun WorkState.copyToTwins() = rigOp("copy_to_twins", JSONObject().apply { selBone?.let { put("bone", it) } }) {
    "انتقلت الحركة إلى ${(it as JSONObject).getInt("bones")} عظمة بباقي الزوايا"
}
