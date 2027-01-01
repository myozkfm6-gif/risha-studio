package com.risha.studio.workspace

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.ArNames
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Text
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

private fun o(vararg p: Pair<String, Any?>) = JSONObject().also { j -> p.forEach { j.put(it.first, it.second) } }

@Composable
private fun Head(t: String) {
    HorizontalDivider(Modifier.padding(vertical = 8.dp))
    Text(t, fontWeight = FontWeight.Bold, fontSize = 13.sp)
}

@Composable
private fun Chips(content: @Composable RowScope.() -> Unit) = Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), content = content)

@Composable
private fun Act2(label: String, onClick: () -> Unit) = AssistChip(onClick, { Text(label, fontSize = 11.sp) })

/** أدوات متقدمة: الطبقة، العظمة المختارة، والخطوط المحددة. */
@Composable
fun AdvancedToolsDialog(st: WorkState, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var msg by remember { mutableStateOf("") }
    var turns by remember { mutableFloatStateOf(2f) }
    var amount by remember { mutableFloatStateOf(0.4f) }
    var count by remember { mutableFloatStateOf(8f) }
    var rev by remember { mutableIntStateOf(0) }
    fun call(method: String, args: JSONObject, done: String = "تم", read: ((JSONObject) -> String)? = null) {
        msg = ""; st.message = null
        st.run { val r = st.project.call(method, args) as? JSONObject; msg = if (read != null && r != null) read(r) else done }
        if (msg.isEmpty()) msg = st.message ?: ""
        st.touch(); rev++
    }
    val layer = st.layer
    val bone = st.selBone
    AlertDialog(onDismissRequest = onClose, title = { Text("أدوات متقدمة") }, confirmButton = { TextButton(onClose) { Text("إغلاق") } }, text = {
        Column(Modifier.heightIn(max = 430.dp).verticalScroll(rememberScrollState())) {
            if (msg.isNotEmpty()) Text(msg, fontSize = 12.sp, color = Brand.SunnyOrange, fontWeight = FontWeight.Bold)

            Text("الطبقة: ${layer?.let { ArNames.ar(it.name) } ?: "—"}", fontWeight = FontWeight.Bold, fontSize = 13.sp)
            if (layer != null) {
                val flag = remember(layer.id, rev) { runCatching { st.project.query("layer_flags", o("layer" to layer.id)) as JSONObject }.getOrNull() }
                var offset by remember(layer.id, rev) { mutableFloatStateOf(flag?.optDouble("offset", 0.0)?.toFloat() ?: 0f) }
                LabeledSlider("تأخير حركة الطبقة (إطار)", offset, -30f..30f, "${offset.roundToInt()}") { offset = it }
                Chips {
                    Act2("طبّق التأخير") { call("layer_flag_set", o("layer" to layer.id, "offset" to offset.roundToInt())) }
                    val fixed = flag?.optBoolean("no_camera") == true
                    FilterChip(fixed, { call("layer_flag_set", o("layer" to layer.id, "no_camera" to !fixed)) }, { Text("ثابتة ضد الكاميرا", fontSize = 11.sp) })
                    if (bone != null) Act2("اربطها بالعظمة المختارة وأبنائها بس") {
                        val all = st.project.summary.bones
                        val keep = linkedSetOf(bone); var more = true
                        while (more) { more = false; all.forEach { b -> if (b.parent != null && b.parent in keep && keep.add(b.id)) more = true } }
                        call("auto_weight", o("layer" to layer.id, "bones" to JSONArray(keep.toList()))) { "انربط ${it.getInt("points")} نقطة بـ${keep.size} عظمة" }
                    }
                    if (layer.kind == "image") Act2("حوّل الصورة لكرتون") { call("toon_image", o("layer" to layer.id), "صارت كرتون («تراجع» يرجعها)") }
                }
            }
            Text("لقطات الظهور (بدلات، ليل ونهار)", fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))
            val comps = remember(rev) { runCatching { (st.project.query("comp_list", JSONObject()) as JSONArray).let { a -> List(a.length()) { a.getString(it) } } }.getOrDefault(emptyList()) }
            Chips { Act2("احفظ الظاهر هسه") { call("comp_save", JSONObject(), "انحفظت اللقطة") } }
            comps.forEachIndexed { i, name ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton({ call("comp_apply", o("index" to i), "ظهرت «$name»") }) { Text(name, fontSize = 12.sp) }
                    TextButton({ call("comp_delete", o("index" to i), "انشالت") }) { Text("×") }
                }
            }

            Head("العظمة: ${bone?.let { id -> st.project.summary.bones.firstOrNull { it.id == id }?.name?.let { ArNames.ar(it) } } ?: "اختار عظمة"}")
            if (bone != null) {
                val flags = remember(rev) { runCatching { st.project.query("bone_flags", JSONObject()) as JSONObject }.getOrNull() }
                fun has(k: String) = flags?.optJSONArray(k)?.let { a -> (0 until a.length()).any { a.getLong(it) == bone } } == true
                Chips {
                    val shy = has("shy"); val noIk = has("no_ik")
                    FilterChip(shy, { call("bone_flag_set", o("bone" to bone, "shy" to !shy)) }, { Text("خجولة (ما تبين)", fontSize = 11.sp) })
                    FilterChip(noIk, { call("bone_flag_set", o("bone" to bone, "no_ik" to !noIk)) }, { Text("الـIK ما يحركها", fontSize = 11.sp) })
                }
                LabeledSlider("دورات المحرك على طول المشهد", turns, -10f..10f, "${turns.roundToInt()}") { turns = it }
                Chips { Act2("خليها تدور (محرك)") { call("motor", o("bone" to bone, "turns" to turns.roundToInt()), "انكتبت مفاتيح الدوران") } }
                LabeledSlider("قوة حركة الصوت", amount, -1.5f..1.5f, "${(amount * 100).roundToInt()}٪") { amount = it }
                Chips {
                    Act2("الصوت يهزها") {
                        val clip = com.risha.studio.export.AudioMix.clips(st.project).firstOrNull { !it.muted }
                        if (clip == null) msg = "ضيف صوت للمشروع أول" else scope.launch {
                            val env = withContext(Dispatchers.IO) { runCatching { com.risha.studio.export.AudioMix.clipEnvelope(ctx, st.project, clip) }.getOrNull() }
                            if (env == null) msg = "ما كدرت أقرا الصوت"
                            else call("sound_drive", o("bone" to bone, "channel" to "rot", "amps" to JSONArray(env.map { it.toDouble() }), "start" to clip.start.toDouble(), "amount" to amount.toDouble())) { "انكتب ${it.getInt("keys")} مفتاح من الصوت" }
                        }
                    }
                    Act2("التكرار يتقدم (نسبي)") { call("cycle_relative", o("on" to true), "كل دورة تكمل من وين خلصت") }
                    Act2("التكرار بمكانه") { call("cycle_relative", o("on" to false), "رجع التكرار العادي") }
                }
            }

            Head("الخطوط المحددة: ${st.selIds.size}")
            val sel = { JSONArray(st.selIds) }
            fun line(method: String, extra: JSONObject.() -> Unit = {}, done: (Int) -> String) =
                call(method, o("layer" to st.layerId, "frame" to st.frame, "ids" to sel()).apply(extra)) { done(it.getInt("count")) }
            LabeledSlider("عدد النسخ على المسار", count, 2f..60f, "${count.roundToInt()}") { count = it }
            Chips {
                Act2("وصّلها بخط واحد") { line("join_strokes") { "انوصل $it خط" }; st.clearSelection() }
                Act2("كرر الشكل على المسار") { line("along_path", { put("count", count.roundToInt()) }) { "انعمل $it شكل" }; st.clearSelection() }
                Act2("خطوط سكتش") { line("sketch_lines") { "انضاف $it خط" } }
                Act2("بسّط النقاط") { line("simplify_lines") { "انشالت $it نقطة" } }
            }
            Text("حدد من أداة «تحديد»، وبعدها افتح هاي القائمة.", fontSize = 10.sp, color = Brand.Muted)
        }
    })
}
