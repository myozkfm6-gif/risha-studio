package com.risha.studio.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Text
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

private fun argb(c: Int) = c.toLong() and 0xFFFFFFFFL

/** لوحة الألوان المرتبطة: كل لون إله معرف ثابت، ومن تغيّره يتغير بكل الرسومات والإطارات. */
@Composable
fun LinkedPaletteSection(st: WorkState) {
    val list = remember(st.tick, st.project.revision) {
        runCatching { (st.project.query("pal_list", JSONObject()) as JSONArray).let { a -> List(a.length()) { a.getJSONObject(it) } } }.getOrDefault(emptyList())
    }
    var naming by remember { mutableStateOf<Long?>(null) }
    fun op(method: String, args: JSONObject, msg: ((JSONObject) -> String)? = null) {
        st.run { val r = st.project.call(method, args) as? JSONObject; if (msg != null && r != null) st.message = msg(r) }; st.touch()
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Text("الألوان المرتبطة", fontSize = 13.sp, fontWeight = FontWeight.ExtraBold)
        Text("غيّر اللون بالمنزلقات فوق، وبعدها اضغط «بدّل» على اللون: يتغير بكل الإطارات.", fontSize = 10.sp, color = Brand.Muted)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AssistChip({ op("pal_add", JSONObject().put("color", argb(st.color))) }, { Text("أضف اللون الحالي", fontSize = 11.sp) })
            AssistChip({ op("pal_auto", JSONObject()) { "انضاف ${it.getInt("added")} لون من المشروع" } }, { Text("سجّل ألوان المشروع", fontSize = 11.sp) })
        }
        list.forEach { w ->
            val id = w.getLong("id"); val c = w.getLong("color").toInt()
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(30.dp).clip(CircleShape).background(Color(c)).border(1.dp, Brand.Line, CircleShape).clickable { st.color = c })
                Text(w.getString("name"), fontSize = 11.sp, maxLines = 1, modifier = Modifier.weight(1f).clickable { naming = id }.padding(horizontal = 6.dp))
                TextButton({ op("pal_set", JSONObject().put("id", id).put("color", argb(st.color))) { "تغير اللون بـ${it.getInt("shapes")} شكل" } }) { Text("بدّل", fontSize = 11.sp) }
                if (st.selIds.isNotEmpty()) {
                    TextButton({ op("pal_apply", JSONObject().put("id", id).put("ids", JSONArray(st.selIds)).put("target", "line")) }) { Text("خط", fontSize = 11.sp) }
                    TextButton({ op("pal_apply", JSONObject().put("id", id).put("ids", JSONArray(st.selIds)).put("target", "fill")) }) { Text("تعبئة", fontSize = 11.sp) }
                }
                TextButton({ op("pal_delete", JSONObject().put("id", id)) }) { Text("×", fontSize = 14.sp) }
            }
        }
    }
    naming?.let { id ->
        var name by remember(id) { mutableStateOf(list.firstOrNull { it.getLong("id") == id }?.getString("name") ?: "") }
        AlertDialog(onDismissRequest = { naming = null }, title = { Text("اسم اللون") },
            text = { OutlinedTextField(name, { name = it }, singleLine = true) },
            confirmButton = { TextButton({ op("pal_rename", JSONObject().put("id", id).put("name", name)); naming = null }) { Text("حفظ") } })
    }
}

/** منظف الرسم (فكتور) ومنظف الرسومات الممسوحة (صور ورق). */
@Composable
fun CleanToolsDialog(st: WorkState, onClose: () -> Unit) {
    var dust by remember { mutableFloatStateOf(4f) }
    var hair by remember { mutableFloatStateOf(14f) }
    var gap by remember { mutableFloatStateOf(8f) }
    var scope by remember { mutableStateOf("frame") }
    var level by remember { mutableFloatStateOf(0.35f) }
    var dark by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf("") }
    val pick = rememberImageLayerPicker(st)
    val image = st.layer?.takeIf { it.kind == "image" }
    AlertDialog(onDismissRequest = onClose, title = { Text("تنظيف الرسومات") },
        confirmButton = { TextButton(onClose) { Text("إغلاق") } },
        text = {
            Column(Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState())) {
                Text("تنظيف الخطوط", fontWeight = FontWeight.Bold, fontSize = 13.sp)
                LabeledSlider("الغبار والنقاط", dust, 0f..30f, "${dust.roundToInt()}") { dust = it }
                LabeledSlider("الشعيرات والذيول الزايدة", hair, 0f..60f, "${hair.roundToInt()}") { hair = it }
                LabeledSlider("سد الفتحات", gap, 0f..40f, "${gap.roundToInt()}") { gap = it }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("frame" to "هذا الرسم", "layer" to "كل إطارات الطبقة", "all" to "كل المشهد").forEach { (k, v) ->
                        FilterChip(scope == k, { scope = k }, { Text(v, fontSize = 11.sp) })
                    }
                }
                Button({
                    st.run {
                        val r = st.project.call("drawing_clean", JSONObject().put("scope", scope).put("layer", st.layerId).put("frame", st.frame)
                            .put("dust", dust.toDouble()).put("hair", hair.toDouble()).put("gap", gap.toDouble())) as JSONObject
                        result = "انشال ${r.getInt("dust")} غبار و${r.getInt("hairs")} شعيرة، انقص ${r.getInt("trimmed")} ذيل، وانسدت ${r.getInt("closed")} فتحة. «تراجع» يرجعها."
                    }
                    st.touch()
                }) { Text("نظّف") }
                if (result.isNotEmpty()) Text(result, fontSize = 11.sp, color = Brand.Muted)
                HorizontalDivider(Modifier.padding(vertical = 8.dp))
                Text("منظف الرسم الممسوح (ورق)", fontWeight = FontWeight.Bold, fontSize = 13.sp)
                OutlinedButton({ pick() }) { Text("استيراد صورة الورقة") }
                if (image == null) Text("بعد الاستيراد اختار طبقة الصورة من «الطبقات».", fontSize = 11.sp, color = Brand.Muted)
                else {
                    LabeledSlider("قوة التنظيف (قليل = يبقي الرصاص الخفيف)", level, 0f..1f, "${(level * 100).roundToInt()}٪") { level = it }
                    Row(verticalAlignment = Alignment.CenterVertically) { Checkbox(dark, { dark = it }); Text("غمّق الخطوط", fontSize = 12.sp) }
                    Button({
                        st.run {
                            val r = st.project.call("scan_clean", JSONObject().put("layer", image.id).put("level", level.toDouble()).put("dark", dark)) as JSONObject
                            st.layerId = r.getLong("layer"); result = "انعملت طبقة «قلم» شفافة، والأصلية انخفت."
                        }
                        st.touch()
                    }) { Text("شيل بياض الورق") }
                    CleanupRow(st, image.id)
                }
            }
        })
}
