package com.risha.studio.workspace

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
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
    var text by st::speakText
    var pick by remember { mutableStateOf<Long?>(null) }
    var useBone by remember { mutableStateOf(mouths.isEmpty() && jaw != null) }
    var secs by remember { mutableFloatStateOf(0f) }
    var clip by remember { mutableStateOf<AudioClip?>(null) }
    val env by produceState<FloatArray?>(null, clip) {
        value = null
        clip?.let { c -> value = withContext(Dispatchers.IO) { runCatching { AudioMix.clipEnvelope(ctx, st.project, c) }.getOrNull() } }
    }
    val ready = text.isNotBlank() && (useBone && jaw != null || !useBone && mouths.isNotEmpty()) && (clip == null || env != null)
    val names = remember(mouths) { mouthLabels(mouths) }
    val go = {
        st.speak(text, pick, if (useBone) jaw?.id else null, secs.takeIf { it > 0f }, env, clip?.start?.roundToInt() ?: st.frame)
        onDismiss()
    }
    // نافذة كاملة العرض: بالعرضي الكتابة يسار والخيارات يمين فكلشي ظاهر، وترتفع فوق الكيبورد
    Dialog(onDismiss, DialogProperties(dismissOnClickOutside = false, usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        BoxWithConstraints(Modifier.fillMaxSize().tapHidesKeyboard().safeDrawingPadding().imePadding().padding(8.dp), contentAlignment = Alignment.Center) {
            val wide = maxWidth > 560.dp
            Surface(Modifier.widthIn(max = 860.dp).fillMaxWidth(), shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, shadowElevation = 12.dp) {
                Column(Modifier.tapHidesKeyboard().padding(horizontal = 16.dp, vertical = 10.dp)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text("خلّي الشخصية تحچي", Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 17.sp, maxLines = 1)
                        TextButton(onDismiss) { Text("إلغاء") }
                        Button(go, enabled = ready) { Text("حرّك الفم") }
                    }
                    val field = @Composable { m: Modifier ->
                        OutlinedTextField(text, { text = it }, m.fillMaxWidth(), label = { Text("اكتب الكلام (عربي أو إنكليزي)") }, minLines = 2, maxLines = 4,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = doneKeyboard())
                    }
                    val options = @Composable {
                        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            if (mouths.isEmpty() && jaw == null) Text("ماكو أشكال فم بهالشخصية. اختار عظمة الفك من اللوحة وارجع، والفك ينفتح وينسد ويا الكلام.", fontSize = 12.sp, color = Brand.RoosterRed)
                            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                if (mouths.isNotEmpty()) FilterChip(!useBone && pick == null, { useBone = false; pick = null }, { Text(if (mouths.size > 1) "كل الأفواه (${mouths.size})" else names[0]) })
                                if (mouths.size > 1) mouths.forEachIndexed { i, m -> FilterChip(!useBone && pick == m.id, { useBone = false; pick = m.id }, { Text(names[i]) }) }
                                if (jaw != null) FilterChip(useBone, { useBone = true }, { Text("عظمة: ${ArNames.ar(jaw.name)}") })
                            }
                            if (clips.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                FilterChip(clip == null, { clip = null }, { Text("بدون صوت") })
                                clips.forEach { c -> FilterChip(clip?.id == c.id, { clip = c }, { Text("ويا: ${c.name}", maxLines = 1) }) }
                            }
                            if (clip == null) {
                                Text((if (secs <= 0f) "المدة: طبيعية حسب طول الكلام" else "المدة: ${"%.1f".format(secs)} ثانية") + " · يبدي من الإطار ${st.frame + 1}", fontSize = 12.sp)
                                Slider(secs, { secs = if (it < 0.3f) 0f else it }, Modifier.height(32.dp), valueRange = 0f..15f)
                            } else Text("الفم ينسد وقت السكوت بالتسجيل. اكتب نفس الكلام المسجل.", fontSize = 11.sp, color = panelMuted())
                        }
                    }
                    val shapes = @Composable {
                        val shown = mouths.firstOrNull { it.id == pick } ?: mouths.firstOrNull()
                        if (!useBone && shown != null) Column {
                            if (!shown.named) Text("أسماء الأفواه ما تدل على الأصوات، فاختارينا حسب انفتاح الرسمة.", fontSize = 11.sp, color = panelMuted())
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                SOUNDS.forEach { (k, ar) -> shown.shapes[k]?.let { Text("$ar ← $it", fontSize = 11.sp, color = panelMuted()) } }
                            }
                        }
                    }
                    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
                        if (wide) Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) { field(Modifier); shapes() }
                            Column(Modifier.weight(1f).padding(top = 8.dp)) { options() }
                        } else Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { field(Modifier); options(); shapes() }
                    }
                }
            }
        }
    }
}

/** أسماء الأفواه للأزرار بدون تكرار: إذا الترجمة نفسها نكتب الاسم الأصلي، وإذا حتى الأصلي نفسه نرقّم. */
fun mouthLabels(mouths: List<SpeakMouth>): List<String> {
    val ar = mouths.map { ArNames.ar(it.name) }
    val full = mouths.mapIndexed { i, m -> if (ar.count { it == ar[i] } > 1 && m.name.trim() != ar[i]) "${ar[i]} (${m.name.trim()})" else ar[i] }
    return full.mapIndexed { i, n -> if (full.count { it == n } > 1) "$n ${full.take(i + 1).count { it == n }}" else n }
}

/** هل بالمشروع هياكل مكررة (شخصية بعدة زوايا، كل زاوية بعظامها وبنفس الأسماء)؟ */
fun WorkState.hasTwins(): Boolean = project.summary.bones.groupingBy { it.name.trim() }.eachCount().count { it.key.isNotEmpty() && it.value > 1 } >= 5

fun WorkState.copyToTwins() = rigOp("copy_to_twins", JSONObject().apply { selBone?.let { put("bone", it) } }) {
    "انتقلت الحركة إلى ${(it as JSONObject).getInt("bones")} عظمة بباقي الزوايا"
}
