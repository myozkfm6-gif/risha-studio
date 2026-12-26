package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

/** عظمة تحكم ذكية (مثل موهو): تدويرها يحرك الشخصية. */
data class SmartBoneUi(val index: Int, val bone: Long, val name: String)
/** طبقة تبديل: خيارات بأسماء (أشكال إيد، فم...). */
data class SwitchUi(val id: Long, val name: String, val options: List<String>)
data class MohoRig(val smart: List<SmartBoneUi>, val switches: List<SwitchUi>) {
    val isEmpty get() = smart.isEmpty() && switches.isEmpty()
}

private var rigCache: Pair<Int, MohoRig>? = null

/** عظام التحكم والتبديل بالمشروع (تتحدّث بس لما يتغير المشروع). */
fun WorkState.mohoRig(): MohoRig {
    val t = tick
    rigCache?.let { if (it.first == t) return it.second }
    val r = runCatching {
        val o = project.query("smart_list", JSONObject()) as JSONObject
        val sm = o.getJSONArray("smart").let { a -> (0 until a.length()).map { i -> a.getJSONObject(i).let { SmartBoneUi(i, it.getLong("bone"), it.getString("name")) } } }
        val sw = o.getJSONArray("switches").let { a -> (0 until a.length()).map { i -> a.getJSONObject(i).let { s ->
            SwitchUi(s.getLong("id"), s.getString("name"), s.getJSONArray("options").let { op -> (0 until op.length()).map { op.getString(it) } })
        } } }
        MohoRig(sm, sw)
    }.getOrDefault(MohoRig(emptyList(), emptyList()))
    rigCache = t to r
    return r
}

/** أسماء عظام التحكم حتى تنكتب جنبها على اللوحة مثل موهو. */
fun WorkState.smartLabels(): Map<Long, String> = mohoRig().smart.associate { it.bone to it.name }

private fun floats(a: Any?): List<Float> = (a as? JSONArray)?.let { j -> (0 until j.length()).map { j.getDouble(it).toFloat() } } ?: emptyList()

/** لوحة عظام التحكم (سحب = تدوير العظمة ويتسجل مفتاح بالإطار الحالي) وطبقات التبديل (نقرة = اختيار من هالإطار). */
@Composable
fun MohoControlsDialog(st: WorkState, onDismiss: () -> Unit) {
    val rig = remember(st.tick) { st.mohoRig() }
    var tab by remember { mutableIntStateOf(if (rig.smart.isNotEmpty()) 0 else if (rig.switches.isNotEmpty()) 1 else 2) }
    var query by remember { mutableStateOf("") }
    val values = remember(st.tick, st.panelFrame) { floats(runCatching { st.project.query("smart_state", obj("frame" to st.frame)) }.getOrNull()) }
    val sel = remember(st.tick, st.panelFrame) { floats(runCatching { st.project.query("switch_state", obj("frame" to st.frame)) }.getOrNull()).map { it.toInt() } }
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), 
        onDismissRequest = onDismiss,
        confirmButton = { TextButton(onDismiss) { Text("تم") } },
        title = { Text("عظام التحكم — الإطار ${st.panelFrame + 1}", fontWeight = FontWeight.Bold) },
        text = {
            Column(Modifier.fillMaxWidth().heightIn(max = 460.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(tab == 0, { tab = 0 }, { Text("العظام الذكية (${rig.smart.size})") })
                    FilterChip(tab == 1, { tab = 1 }, { Text("التبديل (${rig.switches.size})") })
                    FilterChip(tab == 2, { tab = 2 }, { Text("الأدراج") })
                }
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth().padding(vertical = 4.dp), singleLine = true, placeholder = { Text("بحث بالاسم") })
                Text(if (tab == 2) "كل العظام مرتبة بأدراج: افتح الدرج وحرّك أي عظمة برقمها، ويتسجل مفتاح بهالإطار."
                     else if (tab == 0) "حرّك المؤشر: العظمة تدور والشخصية تتغير حيّ (عيون، فم، لفة راس...) ويتسجل مفتاح بهالإطار."
                     else "اختار خيار: يظهر من هالإطار وينخفى الباقي (مثل تبديل الإيد بموهو).", fontSize = 11.sp, color = panelMuted())
                if (tab == 2) Drawers(st, query)
                else if (tab == 0) {
                    val list = rig.smart.filter { query.isBlank() || (it.name.contains(query, true) || ArNames.ar(it.name).contains(query)) }
                    if (list.isEmpty()) Text("ماكو عظام ذكية بهالمشروع.", Modifier.padding(8.dp))
                    LazyColumn {
                        itemsIndexed(list, key = { _, s -> s.index }) { _, s ->
                            var v by remember(values, s.index) { mutableFloatStateOf(values.getOrElse(s.index) { 0f }) }
                            var started by remember { mutableStateOf(false) }
                            Column(Modifier.padding(vertical = 2.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(ArNames.ar(s.name), Modifier.weight(1f), fontSize = 13.sp, color = Color(0xFF16B8C8), fontWeight = FontWeight.Bold)
                                    Text("${(v * 100).roundToInt()}٪", fontSize = 11.sp)
                                }
                                Slider(v, { nv ->
                                    if (!started) { runCatching { st.project.begin() }; started = true }
                                    v = nv
                                    st.run { st.project.call("smart_set", obj("index" to s.index, "value" to nv, "frame" to st.frame)) }
                                }, onValueChangeFinished = { if (started) { runCatching { st.project.commit() }; started = false } })
                            }
                        }
                    }
                } else {
                    val list = rig.switches.withIndex().filter { query.isBlank() || it.value.name.contains(query, true) || it.value.options.any { o -> o.contains(query, true) } }
                    if (list.isEmpty()) Text("ماكو طبقات تبديل بهالمشروع.", Modifier.padding(8.dp))
                    LazyColumn {
                        items(list.size) { k ->
                            val (si, sw) = list[k]
                            Column(Modifier.padding(vertical = 3.dp)) {
                                Text(ArNames.ar(sw.name), fontSize = 13.sp, fontWeight = FontWeight.Bold)
                                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    sw.options.forEachIndexed { oi, name ->
                                        FilterChip(sel.getOrNull(si) == oi, {
                                            st.run { st.project.call("switch_set", obj("id" to sw.id, "option" to oi, "frame" to st.frame)) }
                                        }, { Text(ArNames.ar(name).ifBlank { "خيار ${oi + 1}" }, fontSize = 12.sp) })
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}

/** أدراج العظام: شخصيات ← أدراج ← عظام بمؤشر درجات، وتصفير وإخفاء لكل درج. */
@Composable
private fun Drawers(st: WorkState, query: String) {
    val data = remember(st.tick, st.panelFrame) { runCatching { st.project.query("drawers_get", obj("frame" to st.frame)) as JSONObject }.getOrNull() }
    val sets = data?.optJSONArray("sets") ?: JSONArray(); val bones = data?.optJSONObject("bones") ?: JSONObject()
    fun ids(d: JSONObject) = d.getJSONArray("bones").let { a -> (0 until a.length()).map { a.getLong(it) } }
    fun make(smart: Boolean) = st.run { val n = st.project.call("drawers_auto", obj("smart_only" to smart)); st.message = "انرتبت $n عظمة بأدراج" }
    var shut by remember { mutableStateOf(setOf<String>()) }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        AssistChip({ make(false) }, { Text(if (sets.length() == 0) "رتّب كل العظام بأدراج" else "رتّبها من جديد") })
        if (st.mohoRig().smart.isNotEmpty()) AssistChip({ make(true) }, { Text("الذكية بس") })
    }
    if (sets.length() == 0) { Text("ماكو أدراج بعد.", Modifier.padding(8.dp)); return }
    LazyColumn {
        for (si in 0 until sets.length()) { val set = sets.getJSONObject(si); val ds = set.getJSONArray("drawers")
            if (sets.length() > 1) item("s$si") { Text(ArNames.ar(set.getString("name")), fontWeight = FontWeight.ExtraBold, modifier = Modifier.padding(top = 6.dp)) }
            for (di in 0 until ds.length()) { val d = ds.getJSONObject(di); val key = "$si/$di"; val list = ids(d)
                val shown = list.filter { b -> val n = bones.optJSONObject("$b")?.optString("name") ?: return@filter false; query.isBlank() || n.contains(query, true) || ArNames.ar(n).contains(query) }
                if (shown.isEmpty()) continue
                val open = query.isNotBlank() || key !in shut; val hidden = list.all { bones.optJSONObject("$it")?.optBoolean("hidden") == true }
                item("d$key") {
                    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp).background(Brand.SoftPeach, RoundedCornerShape(10.dp)).clickable { shut = if (key in shut) shut - key else shut + key }.padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("${if (open) "▾" else "◂"} ${ArNames.ar(d.getString("name"))} (${list.size})", Modifier.weight(1f), fontSize = 13.sp, fontWeight = FontWeight.Bold)
                        TextButton({ st.run { st.project.call("drawer_zero", obj("bones" to JSONArray(list), "frame" to st.frame)) } }) { Text("تصفير", fontSize = 12.sp) }
                        TextButton({ st.run { st.project.call("drawer_hide", obj("bones" to JSONArray(list), "hide" to !hidden)) } }) { Text(if (hidden) "إظهار" else "إخفاء", fontSize = 12.sp) }
                    }
                }
                if (open) items(shown.size, key = { "b$key/${shown[it]}" }) { k ->
                    val id = shown[k]; val b = bones.getJSONObject("$id"); val rest = b.getDouble("rest").toFloat()
                    var v by remember(data, id) { mutableFloatStateOf((b.getDouble("deg").toFloat() - rest).coerceIn(-180f, 180f)) }
                    var started by remember { mutableStateOf(false) }
                    Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text((if (b.optBoolean("keyed")) "● " else "") + ArNames.ar(b.getString("name")), Modifier.width(96.dp).clickable { st.selBone = id }, fontSize = 12.sp, maxLines = 1, color = if (b.isNull("smart")) Brand.Charcoal else Color(0xFF16B8C8))
                        Slider(v, { nv -> if (!started) { runCatching { st.project.begin() }; started = true }; v = nv
                            st.run { st.project.call("drawer_key", obj("bone" to id, "deg" to nv + rest, "frame" to st.frame)) } }, Modifier.weight(1f), valueRange = -180f..180f,
                            onValueChangeFinished = { if (started) { runCatching { st.project.commit() }; started = false } })
                        Text("${v.roundToInt()}°", Modifier.width(38.dp), fontSize = 11.sp)
                    }
                }
            } }
    }
}
