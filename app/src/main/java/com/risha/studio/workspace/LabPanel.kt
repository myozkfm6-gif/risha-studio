package com.risha.studio.workspace

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import com.risha.studio.ui.Text
import org.json.JSONArray
import org.json.JSONObject

private fun WorkState.lab(m: String, vararg kv: Pair<String, Any?>, done: ((Any?) -> String)? = null) = run { val r = project.call(m, obj(*kv)); done?.let { message = it(if (r is Number && r.toDouble() % 1.0 == 0.0) r.toLong() else r) } }
private fun WorkState.colorL() = color.toLong() and 0xFFFFFFFFL
/** الخطوط المحددة، أو كل خطوط الطبقة إذا ماكو تحديد. */
private fun WorkState.ids() = JSONArray(selIds)

@Composable
private fun Section(title: String, sub: String, open: Boolean, onToggle: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(14.dp)).background(Brand.Surface)) {
        Row(Modifier.fillMaxWidth().clickable(onClick = onToggle).padding(horizontal = 12.dp, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title, fontWeight = FontWeight.Bold, fontSize = 14.sp, color = Brand.Charcoal)
                Text(sub, fontSize = 11.sp, color = Brand.Muted)
            }
            Icon(if (open) Ic.Up else Ic.Down, Brand.Muted, 18.dp)
        }
        AnimatedVisibility(open) { Column(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(5.dp), content = content) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Acts(content: @Composable FlowRowScope.() -> Unit) = FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), content = content)

@Composable
private fun Act(t: String, icon: Ic? = null, tint: Color = Brand.SunnyOrange, on: Boolean = true, go: () -> Unit) =
    AssistChip(go, { Text(t, fontSize = 12.sp) }, enabled = on, leadingIcon = icon?.let { { Icon(it, tint, 15.dp) } })

/** زر يشغّل أداة لمس على اللوحة، ويطفيها إذا انضغط مرة ثانية. */
@Composable
private fun Touch(st: WorkState, l: Lab) = FilterChip(st.lab == l, { st.lab = if (st.lab == l) null else l; st.labSel = emptySet() }, { Text(l.label, fontSize = 12.sp) }, leadingIcon = { Icon(Ic.Finger, Brand.SunnyOrange, 15.dp) })

@Composable
private fun Note(t: String) = Text(t, fontSize = 11.sp, color = Brand.Muted, lineHeight = 15.sp)

@Composable
private fun PickLayers(st: WorkState, picked: Set<Long>, toggle: (Long) -> Unit) = Acts {
    st.project.summary.layers.asReversed().take(60).forEach { l -> FilterChip(l.id in picked, { toggle(l.id) }, { Text(ArNames.ar(l.name), fontSize = 11.sp, maxLines = 1) }) }
}

/** «ميزات ريشة»: كل ميزة بمكان واحد، تشتغل على الطبقة المختارة (أو الخطوط المحددة). */
@Composable
fun LabPanelContent(st: WorkState, start: String = "") {
    var open by remember { mutableStateOf(start) }
    val s = st.project.summary
    val layer = st.layer
    val info = remember(st.tick, st.frame, st.layerId) { runCatching { st.project.query("layer_plus", obj("layer" to st.layerId, "frame" to st.frame)) as JSONObject }.getOrNull() }
    fun has(k: String) = info != null && !info.isNull(k)
    val toggle = { k: String -> open = if (open == k) "" else k }
    val ctx = LocalContext.current
    Column(Modifier.fillMaxWidth().heightIn(max = 520.dp).verticalScroll(rememberScrollState())) {
        Note("الطبقة: ${layer?.name?.let { ArNames.ar(it) } ?: "—"} · الإطار ${st.frame + 1}" + if (st.selIds.isNotEmpty()) " · على ${st.selIds.size} خط محدد" else "")
        st.lab?.let { l ->
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp).clip(RoundedCornerShape(12.dp)).background(Brand.SunnyOrange.copy(alpha = 0.16f)).padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(l.hint, fontSize = 12.sp, color = Brand.Charcoal, modifier = Modifier.weight(1f)); TextButton({ st.lab = null }) { Text("خلصت") }
            }
        }

        Section("الخطوط والألوان", "خط يرسم نفسه، سُمك متحرك، نقاط لون، تنقيط", open == "line", { toggle("line") }) {
            var len by remember { mutableFloatStateOf(24f) }; var stag by remember { mutableFloatStateOf(1f) }
            Text("الخط يرسم نفسه", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            LabeledSlider("المدة", len, 4f..240f, "${len.toInt()} إطار") { len = it }
            LabeledSlider("خط ورا خط", stag, 0f..1f, "${(stag * 100).toInt()}٪") { stag = it }
            Acts {
                Act("ارسم من هنا", Ic.Pen) { st.lab("draw_on", "layer" to st.layerId, "ids" to st.ids(), "from" to st.frame, "len" to len, "stagger" to stag) { "صار $it خط يرسم نفسه من هالإطار" } }
                Act("امسح من هنا", Ic.Eraser) { st.lab("draw_on", "layer" to st.layerId, "ids" to st.ids(), "from" to st.frame, "len" to len, "stagger" to stag, "erase" to true) { "$it خط ينمسح لوحده من هالإطار" } }
                Act("شيلها") { st.lab("draw_on", "layer" to st.layerId, "ids" to st.ids(), "from" to 0, "len" to 0) }
            }
            var wide by remember { mutableFloatStateOf(1f) }
            Text("سُمك الخط يتحرك", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            LabeledSlider("السُمك", wide, 0f..4f, "×${"%.1f".format(wide)}") { wide = it }
            Acts { Act("مفتاح بهالإطار", Ic.Key) { st.lab("width_key", "layer" to st.layerId, "ids" to st.ids(), "frame" to st.frame, "k" to wide) }; Act("شيلها") { st.lab("width_key", "layer" to st.layerId, "ids" to st.ids(), "frame" to 0, "k" to null) } }
            Text("نقاط لون تذوب", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            LabeledSlider("الحجم", st.labSize, 6f..400f, "${st.labSize.toInt()}") { st.labSize = it }
            Acts { Touch(st, Lab.Dot); Act("شيل النقاط") { st.lab("color_dot", "layer" to st.layerId, "ids" to st.ids(), "color" to null) } }
            var hs by remember { mutableFloatStateOf(14f) }; var ha by remember { mutableFloatStateOf(90f) }
            Text("تنقيط مجلات", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            LabeledSlider("المسافة", hs, 5f..60f, "${hs.toInt()}") { hs = it }; LabeledSlider("الاتجاه", ha, 0f..360f, "${ha.toInt()}°") { ha = it }
            Acts {
                Act("نقّط باللون الحالي") { st.lab("halftone", "layer" to st.layerId, "ids" to st.ids(), "value" to obj("color" to st.colorL(), "size" to hs, "angle" to ha, "from" to 0.0, "to" to 1.0)) }
                Act("شيل التنقيط") { st.lab("halftone", "layer" to st.layerId, "ids" to st.ids(), "value" to null) }
            }
        }

        Section("ظل تلقائي", "جهة ضوء وحدة لكل الرسم", open == "shade", { toggle("shade") }) {
            var an by remember { mutableFloatStateOf(-50f) }; var k by remember { mutableFloatStateOf(0.35f) }; var soft by remember { mutableFloatStateOf(0.35f) }
            LabeledSlider("جهة الضوء", an, -180f..180f, "${an.toInt()}°") { an = it }
            LabeledSlider("القوة", k, 0.05f..1f, "${(k * 100).toInt()}٪") { k = it }
            LabeledSlider("النعومة", soft, 0f..1f, "${(soft * 100).toInt()}٪") { soft = it }
            Acts {
                Act("هالطبقة", Ic.Spark) { st.lab("auto_shade", "layer" to st.layerId, "angle" to an, "strength" to k, "soft" to soft) { "تظلل $it شكل" } }
                Act("كل المشهد", Ic.Spark) { st.lab("auto_shade", "angle" to an, "strength" to k, "soft" to soft) { "تظلل $it شكل" } }
                Act("شيل الظل") { st.lab("auto_shade", "strength" to 0) }
            }
        }

        Section("الأنماط الموحدة", "غيّر اللون مرة وحدة ويتغير بكل مكان", open == "style", { toggle("style") }) {
            val styles = remember(st.tick) { (runCatching { st.project.query("styles", JSONObject()) as JSONArray }.getOrNull())?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty() }
            if (styles.isEmpty()) Note("مثال: سوّي نمط «جلد» وطبّقه على الوجه والإيدين. من تغيّر النمط يتغيرون سوه.")
            styles.forEach { o ->
                val id = o.getLong("id"); val c = o.optLong("fill", o.optLong("line", 0)).toInt()
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(22.dp).clip(CircleShape).background(Color(c)).border(1.dp, Brand.Line, CircleShape))
                    Text(o.getString("name"), fontSize = 12.sp, modifier = Modifier.weight(1f).padding(horizontal = 8.dp), maxLines = 1)
                    TextButton({ st.lab("style_apply", "layer" to st.layerId, "ids" to st.ids(), "style" to id) { "انحط النمط على $it خط" } }) { Text("طبّق", fontSize = 12.sp) }
                    TextButton({ st.lab("style_set", "id" to id, if (o.has("fill")) "fill" to st.colorL() else "line" to st.colorL()) }) { Text("لوّن", fontSize = 12.sp) }
                    TextButton({ st.lab("style_remove", "id" to id) }) { Text("احذف", fontSize = 12.sp, color = Brand.RoosterRed) }
                }
            }
            Acts {
                Act("نمط تعبئة باللون الحالي", Ic.Plus) { st.lab("style_set", "name" to "تعبئة ${styles.size + 1}", "fill" to st.colorL()) }
                Act("نمط خط باللون والحجم", Ic.Plus) { st.lab("style_set", "name" to "خط ${styles.size + 1}", "line" to st.colorL(), "width" to st.size) }
                Act("فك النمط") { st.lab("style_apply", "layer" to st.layerId, "ids" to st.ids(), "style" to 0) }
            }
        }

        Section("ثني وسحب بدون عظام", "منحني، وخطوط حول الوجه (للصور والرسم)", open == "bend", { toggle("bend") }) {
            var n by remember { mutableFloatStateOf(4f) }
            Text("منحني (ذيل، حبل، شعر)", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            LabeledSlider("النقاط", n, 2f..10f, "${n.toInt()}") { n = it }
            Acts {
                Act("حط منحني على الطبقة", Ic.MotionPath) { st.lab("curver_add", "layer" to st.layerId, "n" to n.toInt()); st.lab = Lab.Curver; st.labSel = emptySet() }
                if (has("curver")) { Act("إظهار نقاط التحكم") { st.lab = Lab.Curver; st.labSel = emptySet() }; Act("إخفاء نقاط التحكم") { st.lab = null; st.labSel = emptySet() }; Act("شيله") { st.lab("plus_clear", "layer" to st.layerId, "what" to "curver"); if (st.lab == Lab.Curver) st.lab = null } }
            }
            Text("شبكة من خطوطك", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            Acts {
                Touch(st, Lab.Contour)
                if (has("warp")) { Touch(st, Lab.Warp); Act("شيل الشبكة") { st.labLoops = emptyList(); st.lab("plus_clear", "layer" to st.layerId, "what" to "warp"); st.lab = null } }
            }
            if (st.lab == Lab.Warp || st.lab == Lab.Curver) st.lab?.let { l -> Acts {
                Act("كبّر") { st.labTransform(l, 1.1f, 0f) }; Act("صغّر") { st.labTransform(l, 1 / 1.1f, 0f) }
                Act("لف يمين") { st.labTransform(l, 1f, 8f) }; Act("لف يسار") { st.labTransform(l, 1f, -8f) }
                Act("شيل مفتاح هالإطار") { st.lab("shape_key", "layer" to st.layerId, "what" to if (l == Lab.Curver) "curver" else "warp", "at" to st.frame) }
            } }
        }

        Section("لفّة راس مجسمة", "الرسمة المسطحة تلف كأنها كرة", open == "turn", { toggle("turn") }) {
            Note("اختار طبقات الراس (الوجه، العيون، الخشم). الي فوگ يبرز أكثر.")
            PickLayers(st, st.labPicked) { id -> st.labPicked = if (id in st.labPicked) st.labPicked - id else st.labPicked + id }
            var max by remember { mutableFloatStateOf(38f) }; var bulge by remember { mutableFloatStateOf(0.75f) }
            LabeledSlider("أقصى لفّة", max, 10f..80f, "${max.toInt()}°") { max = it }
            LabeledSlider("البروز", bulge, 0.1f..2f, "${(bulge * 100).toInt()}٪") { bulge = it }
            Acts {
                Act("بعصا تحكم", Ic.Joystick) { st.lab("turn_add", "layers" to JSONArray(st.labLayers()), "max" to max, "bulge" to bulge, "dial" to true) { "انضافت عصا «لفة مجسمة»: حركها بوضع التحريك" }; st.showControllers = true }
                Act("بالإصبع", Ic.Finger) { st.lab("turn_add", "layers" to JSONArray(st.labLayers()), "max" to max, "bulge" to bulge, "dial" to false); st.layerId = st.labLayers().last(); st.lab = Lab.Turn }
                if (has("turn")) Act("شيلها") { st.run { st.project.begin(); try { st.labLayers().forEach { st.project.call("plus_clear", obj("layer" to it, "what" to "turn")) } } finally { st.project.commit() } }; st.lab = null }
            }
        }

        if (s.bones.isNotEmpty()) Section("العظام", "سحب حي بفيزياء، رقعة مفصل، عظام بديلة", open == "bone", { toggle("bone") }) {
            Text("اسحبها حيّة", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            Acts {
                Touch(st, Lab.Swing)
                FilterChip(st.labRecord, { st.labRecord = !st.labRecord }, { Text("سجّل وأنا أسحب", fontSize = 12.sp) })
                Act("ضيف اهتزاز للشعر والذيل", Ic.Wind) { st.rigOp("auto_physics", JSONObject()) { "انضاف الاهتزاز: ${(it as? JSONObject)?.optInt("added") ?: it}" } }
            }
            val bone = s.bones.firstOrNull { it.id == st.selBone }
            Text("العظمة: ${bone?.name?.let { ArNames.ar(it) } ?: "اختار عظمة من اللوحة"}", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            var pr by remember(bone?.id) { mutableFloatStateOf((bone?.length ?: 40f) * 0.22f) }
            LabeledSlider("حجم الرقعة", pr, 3f..200f, "${pr.toInt()}") { pr = it }
            Acts {
                Act("رقعة على المفصل من هالطبقة", on = bone != null) { st.lab("patch_make", "bone" to bone?.id, "target" to st.layerId, "r" to pr) { "انحطت الرقعة: خط الحد عند المفصل يختفي" } }
                val fixed = remember(st.tick, bone?.id) { bone != null && st.skeletonTree().bones.firstOrNull { it.id == bone.id }?.fixedAngle == true }
                FilterChip(fixed, { bone?.let { b -> st.boneSet(b.id, "fixed_angle" to !fixed) } }, { Text("تحافظ على زاويتها", fontSize = 12.sp) }, enabled = bone != null)
            }
            Text("عظام بديلة (إيد أمام / إيد جنب)", fontWeight = FontWeight.Bold, fontSize = 12.sp, color = Brand.DeepPurple)
            var first by remember { mutableStateOf<Long?>(null) }
            Acts {
                if (first == null) Act("الأولى: العظمة المختارة", on = bone != null) { first = bone?.id }
                else Act("الثانية: العظمة المختارة", on = bone != null && bone.id != first) {
                    val a = s.bones.first { it.id == first }
                    st.lab("bone_set_add", "name" to ArNames.ar(a.name), "options" to JSONArray(listOf(obj("name" to ArNames.ar(a.name), "bones" to JSONArray(listOf(a.id))), obj("name" to ArNames.ar(bone!!.name), "bones" to JSONArray(listOf(bone.id)))))) { "صارت مجموعة: وحدة تظهر والثانية تختفي ويا رسمها" }
                    first = null
                }
            }
            val sets = remember(st.tick) { (runCatching { st.project.query("bone_sets", JSONObject()) as JSONArray }.getOrNull())?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty() }
            sets.forEach { o -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(o.getString("name"), fontSize = 12.sp, modifier = Modifier.weight(1f), maxLines = 1)
                val op = o.getJSONArray("options")
                val now = o.optJSONArray("keys")?.let { k -> (0 until k.length()).map { k.getJSONArray(it) }.lastOrNull { it.getInt(0) <= st.frame }?.getInt(1) } ?: 0
                for (i in 0 until op.length()) FilterChip(now == i, { st.lab("bone_set_key", "id" to o.getLong("id"), "frame" to st.frame, "option" to i) }, { Text("${i + 1}", fontSize = 12.sp) }, modifier = Modifier.padding(horizontal = 2.dp))
                TextButton({ st.lab("bone_set_remove", "id" to o.getLong("id")) }) { Text("احذف", fontSize = 12.sp, color = Brand.RoosterRed) }
            } }
        }

        Section("سائل يلتحم", "قطرات تقرب من بعض وتصير وحدة", open == "liquid", { toggle("liquid") }) {
            val now = info?.optDouble("liquid", 0.0)?.toFloat() ?: 0f
            var g by remember(st.layerId, now) { mutableFloatStateOf(if (now > 0) now else 30f) }
            LabeledSlider("مسافة الالتحام", g, 4f..200f, "${g.toInt()}") { g = it }
            Acts { Act(if (now > 0) "حدّث" else "شغّل على الطبقة") { st.lab("liquid_set", "layer" to st.layerId, "gap" to g) }; if (now > 0) Act("شيله") { st.lab("liquid_set", "layer" to st.layerId, "gap" to 0) } }
        }

        Section("قدام وورا تلقائي", "الطبقة تروح ورا وترجع قدام لوحدها", open == "depth", { toggle("depth") }) {
            var z by remember { mutableFloatStateOf(1f) }
            LabeledSlider("العمق", z, -10f..10f, "%.1f".format(z)) { z = it }
            Acts { Act("مفتاح بهالإطار", Ic.Key) { st.lab("depth_key", "layer" to st.layerId, "frame" to st.frame, "z" to z) }; Act("شيل العمق") { st.lab("depth_key", "layer" to st.layerId, "frame" to 0, "z" to null) } }
            Note("تفتر حول طبقة ثانية (قمر حول كوكب، فراشة حول شخصية). اختار الي بالنص:")
            var n by remember { mutableFloatStateOf(48f) }; LabeledSlider("مدة اللفّة", n, 8f..240f, "${n.toInt()} إطار") { n = it }
            Acts { s.layers.filter { it.id != st.layerId }.asReversed().take(30).forEach { l -> Act(ArNames.ar(l.name)) { st.lab("orbit", "layer" to st.layerId, "around" to l.id, "frames" to n, "from" to st.frame) { "صارت تفتر حول «${ArNames.ar(l.name)}»" } } } }
        }

        Section("مجسم ثلاثي الأبعاد", "ملف OBJ من بلندر أو غيره", open == "obj", { toggle("obj") }) {
            val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> if (uris.isNotEmpty()) st.importObj(ctx, uris) }
            Acts {
                Act("استورد OBJ (وملف الألوان MTL)", Ic.Folder) { pick.launch(arrayOf("*/*")) }
                if (has("solid")) Touch(st, Lab.Solid)
            }
            info?.optJSONObject("solid")?.let { o ->
                Note("${o.getInt("faces")} وجه. تكدر تختار الملفين سوه حتى تطلع الألوان.")
                val now = o.getJSONArray("now")
                fun key(vararg kv: Pair<String, Any?>) = st.lab("solid_key", "layer" to st.layerId, "frame" to st.frame, "yaw" to now.getDouble(0), "pitch" to now.getDouble(1), *kv)
                var size by remember(st.layerId, st.tick) { mutableFloatStateOf(o.getDouble("size").toFloat()) }
                LabeledSlider("الحجم", size, 20f..(maxOf(s.width, s.height).toFloat() * 1.5f), "${size.toInt()}") { size = it }
                Acts {
                    Act("ثبّت الحجم") { key("size" to size) }
                    Act("خط حول الأوجه") { key("outline" to if (o.optDouble("outline") > 0) 0.0 else 2.0) }
                    Act("لفّة كاملة", Ic.Turn) { st.run { st.project.begin(); try {
                        val y = now.getDouble(0); val p = now.getDouble(1); val last = s.frames - 1
                        for (i in 0..8) st.project.call("solid_key", obj("layer" to st.layerId, "frame" to st.frame + (last - st.frame) * i / 8, "yaw" to y + 45.0 * i, "pitch" to p))
                    } finally { st.project.commit() } } }
                }
            }
        }

        Section("فيزياء الأجسام", "هرم علب وكرة: وقوع وارتطام حقيقي", open == "body", { toggle("body") }) {
            Note("اختار الطبقات. كل ضغطة تبدّل النوع: جسم ← كرة ← ثابت ← برا.")
            Acts { s.layers.asReversed().take(60).forEach { l ->
                val b = st.labBodies[l.id]
                FilterChip(b != null, { st.labBodies = when { b == null -> st.labBodies + (l.id to LabBody()); !b.round && !b.fixed -> st.labBodies + (l.id to b.copy(round = true)); b.round -> st.labBodies + (l.id to LabBody(fixed = true)); else -> st.labBodies - l.id } },
                    { Text(ArNames.ar(l.name) + when { b == null -> ""; b.fixed -> " · ثابت"; b.round -> " · كرة"; else -> " · جسم" }, fontSize = 11.sp, maxLines = 1) })
            } }
            LabeledSlider("الجاذبية", st.labGravity, 0f..3f, "${(st.labGravity * 100).toInt()}٪") { st.labGravity = it }
            Acts {
                FilterChip(st.labWalls, { st.labWalls = !st.labWalls }, { Text("جدران بحواف الورقة", fontSize = 12.sp) })
                Touch(st, Lab.Throw)
                Act("احسب من هالإطار", Ic.Play, on = st.labBodies.isNotEmpty()) { st.runBodies() }
            }
        }

        Section("ذراع ألعاب وبث", "حرّكها بجويستك، وشاشة نظيفة للبث", open == "play", { toggle("play") }) {
            Note(if (com.risha.studio.engine.Pad.name.isBlank()) "وصّل ذراع ألعاب بالبلوتوث أو السلك، وتشتغل لوحدها." else "موصولة: ${com.risha.studio.engine.Pad.name}")
            Note("العصا اليسار: عصا التحكم المختارة. العصا اليمين: الي بعدها. A تشغيل، B تراجع، X مفتاح، L1/R1 إطار قبل وبعد.")
            Acts {
                Act("شاشة نظيفة للبث", Ic.Video) { st.clean = true }
                listOf(0 to "خلفية المشروع", 0xFF00B140.toInt() to "أخضر", 0xFF0047BB.toInt() to "أزرق", 0xFF000000.toInt() to "أسود").forEach { (c, n) -> FilterChip(st.cleanBg == c, { st.cleanBg = c }, { Text(n, fontSize = 12.sp) }) }
            }
            Note("للرجوع من الشاشة النظيفة: لمستين سريعتين.")
        }
    }
}


fun WorkState.importObj(ctx: android.content.Context, uris: List<android.net.Uri>) = run {
    val texts = uris.map { u -> ctx.contentResolver.openInputStream(u)!!.use { i ->
        val b = i.readNBytesSafe(24 * 1024 * 1024) ?: throw com.risha.studio.engine.EngineError("الملف أكبر من 24 ميغا: قلل أوجه المجسم ببلندر")
        String(b, Charsets.UTF_8)
    } }
    val obj = texts.firstOrNull { t -> t.lineSequence().any { it.startsWith("v ") } } ?: throw com.risha.studio.engine.EngineError("هذا مو ملف OBJ")
    val mtl = texts.firstOrNull { "newmtl" in it }.orEmpty()
    val r = project.call("import_obj", obj("obj" to obj, "mtl" to mtl, "name" to "مجسم")) as JSONObject
    layerId = r.getLong("layer"); lab = Lab.Solid
    message = "انضاف المجسم (${r.getInt("faces")} وجه). اسحبه حتى تدوّره"
}

private fun java.io.InputStream.readNBytesSafe(max: Int): ByteArray? {
    val o = java.io.ByteArrayOutputStream(); val b = ByteArray(65536)
    while (true) { val n = read(b); if (n < 0) return o.toByteArray(); o.write(b, 0, n); if (o.size() > max) return null }
}

/** ألوان قشر البصل: الماضي لون والجاي لون. */
@Composable
fun OnionColors(st: WorkState) {
    val all = listOf(0xFFF43D4E, 0xFFFF8A1E, 0xFF2EB872, 0xFF2EA8E6, 0xFF7A4CC2, 0xFF222222).map { it.toInt() }
    listOf("لون قبل" to true, "لون بعد" to false).forEach { (t, past) ->
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 3.dp)) {
            Text(t, fontSize = 12.sp, modifier = Modifier.width(70.dp))
            all.forEach { c -> val on = (if (past) st.onionPast else st.onionNext) == c
                Box(Modifier.padding(horizontal = 3.dp).size(30.dp).clip(CircleShape).background(Color(c)).border(if (on) 3.dp else 1.dp, if (on) Brand.SunnyOrange else Brand.Line, CircleShape).clickable { if (past) st.onionPast = c else st.onionNext = c }) }
        }
    }
}
