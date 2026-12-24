package com.risha.studio.workspace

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
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Brand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private val ROLES = linkedMapOf("front" to "أمام", "side" to "جنب", "back" to "ظهر")

private fun guessRole(name: String): String? = when {
    listOf("جنب", "جانب", "side", "profile").any { it in name.lowercase() } -> "side"
    listOf("ظهر", "خلف", "back").any { it in name.lowercase() } -> "back"
    listOf("أمام", "امام", "جدام", "front").any { it in name.lowercase() } -> "front"
    else -> null
}

/** لفّة 360: المستخدم يحدد طبقات الأمام والجنب، والمحرك يحسب كل الزوايا. وإذا اللفّة موجودة: لف بيها بالوقت. */
@Composable
fun TurnaroundDialog(st: WorkState, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    val layers = remember(st.tick) { st.project.summary.layers.filter { it.kind == "draw" && it.visible } }
    val role = remember { mutableStateMapOf<Long, String>().apply { layers.forEach { l -> guessRole(l.name)?.let { put(l.id, it) } } } }
    var left by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val turns = remember(st.tick) { st.cachedControllers().filter { it.kind == "turn" && it.name.startsWith("لفّة 360") } }
    var secs by remember { mutableFloatStateOf(3f) }
    fun ids(r: String) = JSONArray(layers.filter { role[it.id] == r }.map { it.id })
    fun run(ok: (Any?) -> String, method: String, args: JSONObject) { busy = true; scope.launch {
        val r = withContext(Dispatchers.Default) { runCatching { st.project.call(method, args) } }
        busy = false; st.touch()
        r.onSuccess { st.message = ok(it); onDismiss() }.onFailure { st.message = "ما زبطت: ${it.message}" }
    } }
    AlertDialog(onDismissRequest = { if (!busy) onDismiss() }, title = { Text("لفّة الشخصية 360") }, text = {
        Column(Modifier.heightIn(max = 430.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
            turns.forEach { c ->
                Text("خلّيها تلف من الوقت الحالي", fontWeight = FontWeight.Bold, fontSize = 14.sp)
                Slider(secs, { secs = it }, valueRange = 1f..8f); Text("المدة ${"%.1f".format(java.util.Locale.US, secs)} ثانية", fontSize = 12.sp, color = Brand.Muted)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("دورة كاملة" to (0 to 360), "دورة بالعكس" to (0 to -360), "يمين" to (0 to 90), "يسار" to (0 to -90), "تنطي ظهرها" to (0 to 180)).forEach { (t, a) ->
                        AssistChip({ run({ "صارت اللفّة: $t" }, "turn_spin", obj("id" to c.id, "frame" to st.frame.toInt(), "secs" to secs, "from" to a.first, "to" to a.second)) }, { Text(t) }, enabled = !busy)
                    }
                }
                HorizontalDivider()
            }
            Text("ارسم الشخصية من جدام بطبقة، ومن الجنب بطبقة ثانية بنفس الألوان، وحددهم هنا. المحرك يحسب كل الزوايا بينهم. رسمة الظهر مو ضرورية.", fontSize = 12.sp, color = Brand.Muted)
            if (layers.isEmpty()) Text("ماكو طبقات رسم ظاهرة بهالمشروع.", fontSize = 13.sp)
            layers.forEach { l ->
                Column {
                    Text(l.name, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { ROLES.forEach { (k, v) -> FilterChip(role[l.id] == k, { if (role[l.id] == k) role.remove(l.id) else role[l.id] = k }, { Text(v) }) } }
                }
            }
            Text("رسمة الجنب تباوع على", fontSize = 13.sp, fontWeight = FontWeight.Bold)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) { FilterChip(!left, { left = false }, { Text("اليمين") }); FilterChip(left, { left = true }, { Text("اليسار") }) }
        }
    }, confirmButton = {
        Button({ run({ r -> (r as JSONObject).let { "صارت اللفّة: تطابقت ${it.getInt("matched")} قطعة." + (if (it.getInt("guessed") > 0) " ${it.getInt("guessed")} ما لگيتلها مقابل بالجنب فقدّرتها." else "") + " حرّك عصا «لفّة 360»، أو افتح هالشاشة مرة ثانية وخليها تلف." } },
            "turn_make", obj("front" to ids("front"), "side" to ids("side"), "back" to ids("back"), "side_left" to left)) }, enabled = !busy && ids("front").length() > 0 && ids("side").length() > 0) { Text("سوّي اللفّة") }
    }, dismissButton = { TextButton(onDismiss, enabled = !busy) { Text("إغلاق") } })
}
