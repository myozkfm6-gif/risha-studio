package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import kotlin.math.roundToInt

/** شنو يتحرك بوجه الشخصية، والتعابير الجاهزة. */
data class FaceInfo(val parts: List<String>, val moods: List<Pair<String, String>>)

fun WorkState.faceInfo(frame: Int): FaceInfo = runCatching {
    val o = project.query("face", obj("frame" to frame)) as JSONObject
    val p = o.getJSONArray("parts"); val m = o.getJSONArray("moods")
    FaceInfo((0 until p.length()).map(p::getString), (0 until m.length()).map { m.getJSONObject(it).let { x -> x.getString("id") to x.getString("name") } })
}.getOrDefault(FaceInfo(emptyList(), emptyList()))

/** تعبير من الإطار الحالي. seconds فارغة = يبقى لنهاية المشهد. */
fun WorkState.express(mood: String, name: String, seconds: Float?, strength: Float, who: String?): Boolean = run {
    val from = frame; val fps = project.summary.fps
    val a = obj("name" to mood, "from" to from, "strength" to strength.toDouble())
    if (seconds != null) a.put("to", from + (seconds * fps).roundToInt())
    if (who != null) a.put("who", who)
    project.call("express", a)
    message = "صار $name من إطار ${from + 1}"
    // نروح لإطار التعبير كامل حتى يشوفه
    mode = Mode.Animate
    frame = (from + (fps * 0.3f).roundToInt()).coerceAtMost(project.summary.frames - 1)
}

/** رمش وتنفس على طول المشهد، والحركات الموجودة تبقى. */
fun WorkState.autoAlive(who: String?): Boolean = run {
    val a = obj("from" to 0, "to" to project.summary.frames - 1, "breathe" to true, "seed" to (System.nanoTime() and 0xffff).toInt())
    if (who != null) a.put("who", who)
    val r = project.call("auto_blink", a) as JSONObject
    val n = r.getInt("blinks")
    message = (if (n > 0) "صارت ترمش $n مرة" else "هالشخصية ما بيها عين ترمش") + (if (r.getInt("breath") > 0) " وتتنفس" else "")
}

/** عيون الشخصية تتابع نقطة تنسحب باللوحة، أو تتابع عظمة مختارة (إيد، كرة، شخصية ثانية). */
fun WorkState.lookAt(target: Long?, seconds: Float?, who: String?): Boolean = run {
    val from = frame
    val a = obj("from" to from)
    if (seconds != null) a.put("to", from + (seconds * project.summary.fps).roundToInt())
    if (target != null) a.put("target", target)
    if (who != null) a.put("who", who)
    val r = project.call("look_at", a) as JSONObject
    mode = Mode.Animate
    selBone = r.getLong("target")
    if (target == null) { poseMode = PoseMode.Move; message = "اسحب النقطة «هدف النظر» والعيون تتابعها" }
    else message = "العيون صارت تتابع العظمة المختارة"
}

private val PARTS = listOf("eyes" to "العيون", "mouth" to "الفم", "brows" to "الحواجب")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FaceDialog(st: WorkState, onDismiss: () -> Unit) {
    val cast by produceState(emptyList<Pair<String, String>>()) { value = withContext(Dispatchers.Default) { sceneCharacters(st.project) } }
    var picked by remember { mutableStateOf<String?>(null) }
    val who = picked ?: cast.firstOrNull()?.first
    val info by produceState<FaceInfo?>(null, st.frame) { value = withContext(Dispatchers.Default) { st.faceInfo(st.frame) } }
    var secs by remember { mutableIntStateOf(2) }
    var strength by remember { mutableFloatStateOf(1f) }
    AlertDialog(onDismissRequest = onDismiss, title = { Text("تعابير الوجه") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (cast.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                cast.forEach { (k, v) -> FilterChip(who == k, { picked = k }, { Text(v, fontSize = 12.sp) }) }
            }
            val i = info
            if (i == null) Text("أشوف وجه الشخصية…", fontSize = 12.sp, color = panelMuted())
            else if (i.parts.isEmpty()) Text("هالشخصية ما بيها وجه يتحرك (عيون أو فم أو حواجب بأقراص أو طبقات تبديل).", fontSize = 12.sp, color = Brand.RoosterRed)
            else {
                Text("يتحرك بيها: " + PARTS.filter { it.first in i.parts }.joinToString("، ") { it.second }, fontSize = 12.sp, color = panelMuted())
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    i.moods.forEach { (id, name) -> Button({ if (st.express(id, name, secs.takeIf { it > 0 }?.toFloat(), strength, who)) onDismiss() }) { Text(name, fontWeight = FontWeight.Bold) } }
                }
            }
            Text("يبدي من الإطار ${st.frame + 1} ويبقى:", fontSize = 12.sp)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(1 to "ثانية", 2 to "ثانيتين", 4 to "4 ثواني", 0 to "لنهاية المشهد").forEach { (k, v) -> FilterChip(secs == k, { secs = k }, { Text(v, fontSize = 12.sp) }) }
            }
            LabeledSlider("الشدة", strength, 0.4f..1.5f, "${(strength * 100).roundToInt()}٪") { strength = it }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val len = secs.takeIf { it > 0 }?.toFloat()
                OutlinedButton({ if (st.lookAt(null, len, who)) onDismiss() }) { Text("العيون تتابع نقطة") }
                st.selBone?.let { b -> OutlinedButton({ if (st.lookAt(b, len, who)) onDismiss() }) { Text("العيون تتابع العظمة المختارة") } }
            }
            Row(verticalAlignment = Alignment.CenterVertically) { OutlinedButton({ if (st.autoAlive(who)) onDismiss() }) { Text("رمش وتنفس تلقائي") } }
        }
    }, confirmButton = { TextButton(onDismiss) { Text("إغلاق") } })
}
