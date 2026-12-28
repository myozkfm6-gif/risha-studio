package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.EngineError
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

// ───────────── بيانات من النواة ─────────────

data class TreeBone(
    val id: Long, val name: String, val parent: Long?, val depth: Int, val locked: Boolean, val hidden: Boolean,
    val part: String?, val layers: List<Long>, val children: Int, val fixedAngle: Boolean = false, val squash: Float = 0f,
)
data class TreeLayer(val id: Long, val name: String, val part: String?, val view: String?, val bones: List<Long>, val rigid: Boolean)
data class SkeletonTree(val character: String?, val bones: List<TreeBone>, val layers: List<TreeLayer>)

data class Ctl(
    val id: Long, val name: String, val kind: String, val x: Float, val y: Float,
    val ux: Float, val uy: Float, val radius: Float, val visible: Boolean, val locked: Boolean,
    val keyed: Boolean, val bindings: Int, val actions: Int, val dial: Boolean = false,
)

data class PartGuess(val layer: Long, val name: String, val part: String, val confidence: Float, val source: String, val alternatives: List<String>)
data class CharAnalysis(val kind: String, val kindConfidence: Float, val parts: List<PartGuess>, val ambiguous: Set<Long>, val notes: List<String>, val flat: Boolean)

data class ViewCoverage(val direction: String, val nearest: String?, val off: Float, val missing: Boolean)
data class ViewSetInfo(val id: Long, val name: String, val controller: Long?, val yaw: Float, val views: List<Pair<String, Float>>, val weights: List<Float>, val coverage: List<ViewCoverage>)

private fun JSONObject.longOrNull(k: String): Long? = if (!has(k) || isNull(k)) null else getLong(k)
private fun JSONObject.strOrNull(k: String): String? = if (!has(k) || isNull(k)) null else getString(k)
private fun JSONArray.longs(): List<Long> = (0 until length()).map { getLong(it) }

fun WorkState.skeletonTree(): SkeletonTree {
    val o = project.query("skeleton_tree", JSONObject()) as JSONObject
    val bones = o.getJSONArray("bones").let { a ->
        (0 until a.length()).map { i ->
            val b = a.getJSONObject(i)
            TreeBone(b.getLong("id"), b.getString("name"), b.longOrNull("parent"), b.getInt("depth"), b.optBoolean("locked"), b.optBoolean("hidden"),
                b.strOrNull("part"), b.getJSONArray("layers").longs(), b.optInt("children"), b.optBoolean("fixed_angle"), b.optDouble("squash", 0.0).toFloat())
        }
    }
    val layers = o.getJSONArray("layers").let { a ->
        (0 until a.length()).map { i ->
            val l = a.getJSONObject(i)
            TreeLayer(l.getLong("id"), l.getString("name"), l.strOrNull("part"), l.strOrNull("view"), l.getJSONArray("bones").longs(), l.optBoolean("rigid"))
        }
    }
    return SkeletonTree(o.strOrNull("character"), bones, layers)
}

/** شجرة العظام للوحات: الشخصية الثقيلة تنقرا بخيط ثاني واللوحة القديمة تبقى ظاهرة لحد ما تجهز. */
@Composable
fun rememberTree(st: WorkState): SkeletonTree? {
    if (st.project.summary.bones.size <= 150) return remember(st.tick) { runCatching { st.skeletonTree() }.getOrNull() }
    val s = produceState<SkeletonTree?>(null, st.tick) {
        kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { runCatching { st.skeletonTree() }.getOrNull() }?.let { value = it }
    }
    return s.value
}

fun WorkState.controllerList(): List<Ctl> {
    val a = project.query("controllers", obj("frame" to frame.toDouble())) as JSONArray
    return (0 until a.length()).map { i ->
        val c = a.getJSONObject(i)
        val v = c.getJSONArray("value"); val ui = c.getJSONArray("ui")
        Ctl(c.getLong("id"), c.getString("name"), c.getString("kind"), v.getDouble(0).toFloat(), v.getDouble(1).toFloat(),
            ui.getDouble(0).toFloat(), ui.getDouble(1).toFloat(), ui.getDouble(2).toFloat(), c.getBoolean("visible"), c.getBoolean("locked"),
            c.getBoolean("keyed"), c.getInt("bindings"), c.getInt("actions"), c.optBoolean("dial"))
    }
}

fun WorkState.analyzeCharacter(): CharAnalysis {
    val o = project.query("analyze_character", JSONObject()) as JSONObject
    val parts = o.getJSONArray("parts").let { a ->
        (0 until a.length()).map { i ->
            val p = a.getJSONObject(i)
            PartGuess(p.getLong("layer"), p.getString("name"), p.getString("part"), p.getDouble("confidence").toFloat(), p.getString("source"),
                p.optJSONArray("alternatives")?.let { x -> (0 until x.length()).map { x.getString(it) } } ?: emptyList())
        }
    }
    return CharAnalysis(o.getString("kind"), o.getDouble("kind_confidence").toFloat(), parts, o.getJSONArray("ambiguous").longs().toSet(),
        o.getJSONArray("notes").let { n -> (0 until n.length()).map { n.getString(it) } }, o.getBoolean("flat_image"))
}

fun WorkState.viewSets(): List<ViewSetInfo> {
    val a = project.query("view_sets", obj("frame" to frame.toDouble())) as JSONArray
    return (0 until a.length()).map { i ->
        val v = a.getJSONObject(i)
        val views = v.getJSONArray("views").let { x -> (0 until x.length()).map { x.getJSONObject(it).let { w -> w.getString("name") to w.getDouble("yaw").toFloat() } } }
        val weights = v.getJSONArray("weights").let { x -> (0 until x.length()).map { x.getDouble(it).toFloat() } }
        val cov = v.getJSONArray("coverage").let { x ->
            (0 until x.length()).map { x.getJSONObject(it).let { c -> ViewCoverage(c.getString("direction"), c.strOrNull("nearest"), c.getDouble("off").toFloat(), c.getBoolean("missing")) } }
        }
        ViewSetInfo(v.getLong("id"), v.getString("name"), v.longOrNull("controller"), v.getDouble("yaw").toFloat(), views, weights, cov)
    }
}

// ───────────── أسماء عربية ─────────────

val KIND_AR = linkedMapOf(
    "human" to "إنسان", "dog" to "كلب", "cat" to "قطة", "bird" to "طائر", "horse" to "حصان", "fish" to "سمكة",
    "snake" to "أفعى", "dragon" to "تنين", "fantasy" to "مخلوق خيالي", "cartoon" to "شخصية كرتونية", "robot" to "روبوت",
    "monster" to "وحش", "insect" to "حشرة", "quadruped" to "رباعي الأرجل", "custom" to "مخصص", "object" to "جسم/أداة",
)

val PART_AR = linkedMapOf(
    "head" to "رأس", "neck" to "رقبة", "body" to "جسم", "chest" to "صدر", "hip" to "حوض", "arm" to "ذراع", "forearm" to "ساعد",
    "hand" to "يد", "finger" to "إصبع", "leg" to "رجل", "shin" to "ساق", "foot" to "قدم", "front_leg" to "رجل أمامية",
    "back_leg" to "رجل خلفية", "paw" to "كف حيوان", "tail" to "ذيل", "wing" to "جناح", "ear" to "أذن", "eye" to "عين",
    "eyebrow" to "حاجب", "mouth" to "فم", "nose" to "أنف", "hair" to "شعر", "fin" to "زعنفة", "horn" to "قرن",
    "pelvis" to "حوض", "spine" to "عمود فقري", "torso" to "جذع", "arm_upper" to "عضد", "arm_lower" to "ساعد", "leg_upper" to "فخذ",
    "leg_lower" to "ساق", "leg_front" to "رجل أمامية", "leg_front_lower" to "ساق أمامية", "leg_back" to "رجل خلفية",
    "leg_back_lower" to "ساق خلفية", "paw_front" to "كف أمامي", "paw_back" to "كف خلفي", "beak" to "منقار", "face_detail" to "تفصيل وجه",
    "pupil" to "بؤبؤ", "jaw" to "فك", "hoof" to "حافر", "root" to "الجذر", "accessory" to "إكسسوار", "clothes" to "ملابس", "background" to "خلفية", "unknown" to "غير معروف",
)

fun partAr(p: String?): String {
    if (p == null) return "—"
    val side = when { p.endsWith("_l") -> " يسار"; p.endsWith("_r") -> " يمين"; else -> "" }
    val base = p.removeSuffix("_l").removeSuffix("_r")
    return (PART_AR[base] ?: base) + side
}

val VIEW_AR = linkedMapOf(
    "front" to "أمام", "front_right" to "ثلاثة أرباع يمين", "right" to "جانب يمين", "back_right" to "خلف ثلاثة أرباع يمين",
    "back" to "خلف", "back_left" to "خلف ثلاثة أرباع يسار", "left" to "جانب يسار", "front_left" to "ثلاثة أرباع يسار",
)

// ───────────── لوحة الهيكل ─────────────

@Composable
fun RigPanelBox(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.width(310.dp).heightIn(max = 520.dp).shadow(12.dp, RoundedCornerShape(22.dp)).clip(RoundedCornerShape(22.dp)).background(Brand.Card).padding(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 16.sp, modifier = Modifier.weight(1f))
            ToolButton(Ic.Close, "إغلاق", onClick = onClose)
        }
        content()
    }
}

@Composable
fun SkeletonPanel(st: WorkState, onClose: () -> Unit) {
    val tree = rememberTree(st)
    var confirmReplace by remember { mutableStateOf(false) }
    var rename by remember { mutableStateOf<TreeBone?>(null) }
    RigPanelBox("شجرة الهيكل", onClose) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            AssistChip({ st.autoBuild(false) { confirmReplace = true } }, { Text("بناء تلقائي") }, leadingIcon = { Icon(Ic.Wand, Brand.SunnyOrange, 16.dp) })
            AssistChip({ st.autoBind() }, { Text("ربط تلقائي") }, leadingIcon = { Icon(Ic.Link, Brand.VividPurple, 16.dp) })
            AssistChip({ st.autoWeight() }, { Text("أوزان تلقائية") })
            AssistChip({ st.rigOp("auto_name_bones") { "سُمّيت ${(it as JSONObject).getInt("renamed")} عظمة" } }, { Text("تسمية تلقائية") })
            AssistChip({ st.jointTest() }, { Text("فحص المفاصل") })
        }
        if (tree == null && st.project.summary.bones.isNotEmpty()) Text("جارٍ قراءة ${st.project.summary.bones.size} عظمة…", fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.padding(vertical = 8.dp))
        else if (tree == null || tree.bones.isEmpty()) {
            Text("ماكو عظام بعد. ارسم كل جزء بطبقة (رأس، جسم، ذراع يمين…) ثم اضغط «بناء تلقائي»، أو استعمل أداة إضافة عظمة.",
                fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.padding(vertical = 8.dp))
        } else {
            Text("${tree.bones.size} عظمة · النوع: ${KIND_AR[tree.character] ?: "تلقائي"}", fontSize = 11.sp, color = Brand.Muted, modifier = Modifier.padding(vertical = 4.dp))
            Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
                tree.bones.forEach { b ->
                    val sel = b.id == st.selBone
                    Row(Modifier.fillMaxWidth().padding(start = (b.depth * 12).coerceAtMost(96).dp, top = 2.dp).clip(RoundedCornerShape(10.dp))
                        .background(if (sel) Color(0x22DC3A30) else Brand.Surface).border(1.dp, if (sel) Brand.SunnyOrange else Brand.Line, RoundedCornerShape(10.dp))
                        .clickable { st.selBone = b.id }.padding(horizontal = 6.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Icon(Ic.Bone, if (b.hidden) Brand.Muted else Brand.VividPurple, 14.dp)
                        Spacer(Modifier.width(4.dp))
                        Column(Modifier.weight(1f)) {
                            Text(ArNames.ar(b.name), fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(listOfNotNull(b.part?.let { partAr(it) }, if (b.layers.isNotEmpty()) "${b.layers.size} طبقة" else null).joinToString(" · "), fontSize = 10.sp, color = Brand.Muted)
                        }
                        Box(Modifier.size(26.dp).clickable { st.boneSet(b.id, "hidden" to !b.hidden) }, contentAlignment = Alignment.Center) { Icon(if (b.hidden) Ic.EyeOff else Ic.Eye, Brand.DeepPurple, 15.dp) }
                        Box(Modifier.size(26.dp).clickable { st.boneSet(b.id, "locked" to !b.locked) }, contentAlignment = Alignment.Center) { Icon(if (b.locked) Ic.Lock else Ic.Unlock, Brand.DeepPurple, 15.dp) }
                    }
                }
            }
            st.selBone?.let { id ->
                val b = tree.bones.firstOrNull { it.id == id }
                if (b != null) Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    AssistChip({ rename = b }, { Text("تسمية") })
                    AssistChip({ st.rigOp("duplicate_bone", obj("bone" to id)) { "تكررت العظمة" } }, { Text("تكرار") })
                    AssistChip({ st.rigOp("mirror_bone", obj("bone" to id)) { "انعكست ${(it as JSONObject).getJSONArray("bones").length()} عظمة" } }, { Text("مرآة") })
                    AssistChip({ st.rigOp("mirror_limb", obj("bone" to id)) { (it as JSONObject).let { r -> "انسخ الطرف للجهة الثانية: ${r.getJSONArray("bones").length()} عظمة و${r.getInt("strokes")} خط" } } }, { Text("نسخ للمقابل (عظم ورسم)") })
                    AssistChip({ st.rigOp("limb_template", obj("bone" to id, "kind" to "hand")) { "انضافت إيد على طرف ${b.name}. اربط رسمها بيها" } }, { Text("+ إيد بأصابع") })
                    AssistChip({ st.rigOp("limb_template", obj("bone" to id, "kind" to "foot")) { "انضافت قدم على طرف ${b.name}. اربط رسمها بيها" } }, { Text("+ قدم") })
                    AssistChip({ st.rigOp("bind_layer_to", obj("layer" to st.layerId, "bones" to JSONArray(listOf(id)))) { "انربطت الطبقة بـ${b.name}" } }, { Text("اربط الطبقة الحالية") })
                    AssistChip({ st.rigOp("bone_flip", obj("bone" to id, "frame" to st.frame)) { "انقلبت العظمة من الإطار ${st.frame + 1}" } }, { Text("اقلبها من هذا الإطار") })
                    FilterChip(b.squash > 0f, { st.boneSet(id, "squash" to (if (b.squash <= 0f) 1.0 else if (b.squash < 1.5f) 2.0 else 0.0)) }, { Text(if (b.squash <= 0f) "مط وكبس" else if (b.squash < 1.5f) "مط وكبس: حجم ثابت" else "مط وكبس: مبالغ") })
                    if (b.parent != null) FilterChip(b.fixedAngle, { st.boneSet(id, "fixed_angle" to !b.fixedAngle) }, { Text("زاوية مستقلة (القدم تبقى عدلة)") })
                    AssistChip({ st.addControllerFor(id) }, { Text("عصا لهذي العظمة") })
                }
            }
        }
    }
    if (confirmReplace) ConfirmDialog("استبدال الهيكل الحالي؟", "يوجد هيكل وربط يدوي. البناء التلقائي يستبدلهم (تقدر تتراجع بعدين).", "استبدال",
        onDismiss = { confirmReplace = false }) { confirmReplace = false; st.autoBuild(true) {} }
    rename?.let { b ->
        var n by remember(b.id) { mutableStateOf(b.name) }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { rename = null }, title = { Text("اسم العظمة") }, text = { OutlinedTextField(n, { n = it }, singleLine = true) },
            confirmButton = { TextButton({ st.boneSet(b.id, "name" to n.take(60)); rename = null }) { Text("حفظ") } },
            dismissButton = { TextButton({ rename = null }) { Text("إلغاء") } })
    }
}

// ───────────── لوحة فهم الشخصية ─────────────

@Composable
fun CharacterPanel(st: WorkState, onClose: () -> Unit) {
    val an = remember(st.tick) { runCatching { st.analyzeCharacter() }.getOrNull() }
    val tree = rememberTree(st)
    var pick by remember { mutableStateOf<PartGuess?>(null) }
    RigPanelBox("فهم الشخصية", onClose) {
        if (an == null) { Text("تعذّر التحليل", color = Brand.RoosterRed); return@RigPanelBox }
        Text("النوع المقترح: ${KIND_AR[an.kind] ?: an.kind} (${(an.kindConfidence * 100).roundToInt()}٪)", fontWeight = FontWeight.Bold, fontSize = 13.sp, color = Brand.DeepPurple)
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            FilterChip(tree?.character == null, { st.rigOp("set_character", obj("kind" to null)) { null } }, { Text("تلقائي", fontSize = 11.sp) })
            KIND_AR.forEach { (k, v) -> FilterChip(tree?.character == k, { st.rigOp("set_character", obj("kind" to k)) { null } }, { Text(v, fontSize = 11.sp) }) }
        }
        if (an.flat) Text("⚠ الشخصية صورة وحدة بدون طبقات. افصل الأجزاء بطبقات حتى نبني عظام صحيحة؛ ما راح نخترع أجزاء.", fontSize = 11.sp, color = Brand.RoosterRed)
        an.notes.forEach { Text("• $it", fontSize = 11.sp, color = Brand.Muted) }
        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
            an.parts.forEach { p ->
                val amb = p.layer in an.ambiguous
                Row(Modifier.fillMaxWidth().padding(vertical = 2.dp).clip(RoundedCornerShape(10.dp)).background(if (amb) Color(0x22F43D4E) else Brand.Surface)
                    .border(1.dp, if (amb) Brand.RoosterRed else Brand.Line, RoundedCornerShape(10.dp)).clickable { pick = p }.padding(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(ArNames.ar(p.name), fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text("${partAr(p.part)} · ${(p.confidence * 100).roundToInt()}٪ · ${if (p.source == "user") "من المستخدم" else if (p.source == "name") "من الاسم" else "من الشكل"}", fontSize = 10.sp, color = Brand.Muted)
                    }
                    if (amb) Text("اختر", fontSize = 11.sp, color = Brand.RoosterRed, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
    pick?.let { p ->
        AlertDialog(onDismissRequest = { pick = null }, title = { Text("شنو هذا الجزء؟ (${p.name})") }, text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                val sides = listOf("", "_l", "_r")
                val opts = (p.alternatives + PART_AR.keys.filter { it != "unknown" }).distinct()
                opts.chunked(3).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        row.forEach { o -> FilterChip(p.part == o, { st.setPart(p.layer, o); pick = null }, { Text(partAr(o), fontSize = 11.sp) }) }
                    }
                }
                Text("الجهة:", fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    val base = p.part.removeSuffix("_l").removeSuffix("_r")
                    sides.forEach { s -> FilterChip(p.part == base + s, { st.setPart(p.layer, base + s); pick = null }, { Text(when (s) { "_l" -> "يسار"; "_r" -> "يمين"; else -> "وسط" }, fontSize = 11.sp) }) }
                }
            }
        }, confirmButton = { TextButton({ pick = null }) { Text("إغلاق") } })
    }
}

// ───────────── لوحة الاتجاهات (360°) ─────────────

@Composable
fun ViewsPanel(st: WorkState, onClose: () -> Unit) {
    val sets = remember(st.tick, st.panelFrame) { runCatching { st.viewSets() }.getOrDefault(emptyList()) }
    val tree = rememberTree(st)
    val cur = tree?.layers?.firstOrNull { it.id == st.layerId }
    RigPanelBox("الاتجاهات والدوران 360°", onClose) {
        Text("ارسم كل اتجاه بطبقات خاصة بيه وحدد اتجاه كل طبقة. عصا «الجسم» تلف الشخصية وتبدّل الرسومات.", fontSize = 11.sp, color = Brand.Muted)
        Text("اتجاه الطبقة الحالية (${cur?.name ?: "—"}):", fontSize = 12.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 6.dp))
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            FilterChip(cur?.view == null, { st.setView(st.layerId, null) }, { Text("كل الاتجاهات", fontSize = 11.sp) })
            VIEW_AR.forEach { (k, v) -> FilterChip(cur?.view == k, { st.setView(st.layerId, k) }, { Text(v, fontSize = 11.sp) }) }
        }
        AssistChip({ st.rigOp("viewset_auto", JSONObject()) { "انبنت مجموعة الاتجاهات وانربطت بعصا" } }, { Text("بناء مجموعة الاتجاهات") }, leadingIcon = { Icon(Ic.Turn, Brand.SunnyOrange, 16.dp) })
        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
            sets.forEach { vs ->
                Text("${ArNames.ar(vs.name)} · الزاوية الآن ${vs.yaw.roundToInt()}°", fontWeight = FontWeight.Bold, fontSize = 13.sp, color = Brand.DeepPurple, modifier = Modifier.padding(top = 6.dp))
                vs.views.forEachIndexed { i, (n, yaw) ->
                    val w = vs.weights.getOrElse(i) { 0f }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${VIEW_AR[n] ?: n} (${yaw.roundToInt()}°)", fontSize = 11.sp, modifier = Modifier.weight(1f))
                        LinearProgressIndicator({ w }, Modifier.width(80.dp), color = Brand.SunnyOrange)
                    }
                }
                val miss = vs.coverage.filter { it.missing }
                if (miss.isNotEmpty()) Text("⚠ اتجاهات ناقصة (راح تستعمل الأقرب بدون اختراع رسم): " + miss.joinToString("، ") { VIEW_AR[it.direction] ?: it.direction },
                    fontSize = 11.sp, color = Brand.RoosterRed)
            }
        }
    }
}

// ───────────── العصي الدائرية فوق اللوحة ─────────────

/** طبقة العصي: كل عصا دائرة بمقبض. السحب = تحريك حي فوري، الإفلات = أمر حقيقي (مفتاح بوضع التحريك).
 *  عصي العظام تنعرض بلوحة يسار بثلاث أقسام (الرأس، الجسم والإيدين، الرجلين والباقي) دائرة تحت دائرة. */
@Composable
fun JoystickOverlay(st: WorkState, modifier: Modifier = Modifier) {
    if (!st.showControllers) return
    val few = remember(st.tick) { st.cachedControllers().size <= 12 }
    val at = if (few) st.frame else st.panelFrame // هواي عصي: وقت التشغيل تنتظر، وترجع تتحدث من يوگف
    val ctls = remember(st.tick, at) { st.cachedControllers() }
    val dens = LocalDensity.current
    val free = ctls.filter { it.visible && it.kind != "bone" }
    val bones = ctls.filter { it.visible && it.kind == "bone" }
    // مواقع العصي محفوظة كنسبة من يسار اللوحة: نثبّت الاتجاه حتى ما تنعكس بالواجهة العربية
    CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Ltr) {
        // المقاس يتعرف من أول رسمة (بدون انتظار إطار ثاني) حتى العصي تبين فوراً
        BoxWithConstraints(modifier.fillMaxSize()) {
            val bw = constraints.maxWidth.toFloat(); val bh = constraints.maxHeight.toFloat()
            if (bw > 0f) free.forEach { c -> key(c.id) { Joystick(st, c, bw, bh, dens.density) } }
            if (bones.isNotEmpty() && st.boneSticks) BoneStickPanel(st, bones)
            if (bones.isNotEmpty()) {
                // زر صغير يطوي/يفتح لوحة عصي العظام
                Box(Modifier.align(Alignment.TopStart).padding(start = if (st.boneSticks) 0.dp else 4.dp, top = 4.dp).offset(x = if (st.boneSticks) 232.dp else 0.dp)
                    .size(30.dp).clip(CircleShape).background(Color(0xDD1B1B24)).clickable { st.boneSticks = !st.boneSticks }, contentAlignment = Alignment.Center) {
                    Text(if (st.boneSticks) "‹" else "›", color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

private val SECTION_NAMES = listOf("الرأس والوجه", "الجسم والإيدين", "الرجلين والباقي")

/** لوحة يسار بثلاث أعمدة: كل عمود قسم، والعصي دائرة تحت دائرة وتنسحب لفوق وجوه إذا كثرت. */
@Composable
private fun BoxScope.BoneStickPanel(st: WorkState, bones: List<Ctl>) {
    val cols = (0..2).map { sec -> bones.filter { it.ux.toInt().coerceIn(0, 2) == sec }.sortedBy { it.uy } }
    Row(Modifier.align(Alignment.TopStart).width(230.dp).fillMaxHeight().background(Color(0xB0101016)).padding(2.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        cols.forEachIndexed { sec, list ->
            // قائمة كسولة: مئات العصي، وترتسم بس الي ظاهرة
            androidx.compose.foundation.lazy.LazyColumn(Modifier.weight(1f).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
                item { Text(SECTION_NAMES[sec], color = Color(0xFF16B8C8), fontSize = 9.sp, fontWeight = FontWeight.Bold, maxLines = 1, modifier = Modifier.padding(vertical = 3.dp)) }
                if (list.isEmpty()) item { Text("—", color = Color(0x66FFFFFF), fontSize = 10.sp) }
                items(list.size, key = { list[it].id }) { StickDial(st, list[it], 60.dp) }
            }
        }
    }
}

/** شكل العصا مثل موهو: قرص غامق بتدريجات، حلقة ملونة، وإبرة (للعجلة) أو مقبض حر (للعصا). */
@Composable
private fun StickDial(st: WorkState, c: Ctl, sizeDp: androidx.compose.ui.unit.Dp, modifier: Modifier = Modifier, editMove: ((Offset) -> Unit)? = null, editEnd: (() -> Unit)? = null) {
    // حالة المقبض مربوطة بالعصا فقط (مو بقيمتها) حتى ما تضيع أثناء السحب، وتتزامن ويا المحرك من ما نكون ساحبين
    var knob by remember(c.id) { mutableStateOf(Offset(c.x, c.y)) }
    var dragging by remember(c.id) { mutableStateOf(false) }
    if (!dragging && (knob.x != c.x || knob.y != c.y)) knob = Offset(c.x, c.y)
    val cur by rememberUpdatedState(c)
    val sel = st.selController == c.id
    val ring = if (c.locked) Brand.Muted else if (c.keyed) Brand.SunnyOrange else if (c.dial) Color(0xFF16B8C8) else Brand.VividPurple
    Column(modifier.padding(vertical = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Canvas(Modifier.size(sizeDp).pointerInput(c.id, st.ctlEdit) {
            var lastTap = 0L
            awaitEachGesture {
                // لمسة أولى = استجابة فورية (بدون مسافة بدء)، حتى العصا تتحرك من أول بكسل
                val down = awaitFirstDown(requireUnconsumed = false)
                down.consume()
                val r = size.width / 2f
                val now = System.currentTimeMillis()
                if (st.ctlEdit && editMove != null) {
                    var last = down.position
                    while (true) {
                        val ev = awaitPointerEvent(); val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                        if (!ch.pressed) break
                        editMove(ch.position - last); last = ch.position; ch.consume()
                    }
                    editEnd?.invoke(); return@awaitEachGesture
                }
                st.selController = c.id
                if (cur.locked) return@awaitEachGesture
                val startKnob = knob
                var moved = false
                dragging = true
                fun at(p: Offset) { knob = toKnob(p, r, cur.dial); st.dragController(c.id, knob) }
                // العجلة تبدأ من مكان اللمسة؛ العصا الحرة كذلك (مثل موهو: المقبض يلحق الإصبع)
                while (true) {
                    val ev = awaitPointerEvent(); val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                    if (!ch.pressed) { ch.consume(); break }
                    if (!moved && (ch.position - down.position).getDistance() > 2f) moved = true
                    if (moved) at(ch.position)
                    ch.consume()
                }
                dragging = false
                if (moved) st.releaseController(c.id, knob)
                else if (now - lastTap < 320) { knob = Offset(if (cur.dial) 1f else 0f, 0f); st.dragController(c.id, knob); st.releaseController(c.id, knob); lastTap = 0L }
                else { lastTap = now; if (startKnob != knob) knob = startKnob }
            }
        }) {
            val center = Offset(size.width / 2, size.height / 2)
            val rad = size.minDimension / 2
            drawCircle(Color(0xD91B1B24), rad, center)
            drawCircle(Color(0x22FFFFFF), rad * 0.62f, center, style = Stroke(1.2f))
            // تدريجات كل 30°
            for (i in 0 until 12) {
                val a = Math.toRadians(i * 30.0); val cs = kotlin.math.cos(a).toFloat(); val sn = kotlin.math.sin(a).toFloat()
                val inner = if (i % 3 == 0) rad - 9f else rad - 6f
                drawLine(Color(0x88FFFFFF), Offset(center.x + cs * inner, center.y + sn * inner), Offset(center.x + cs * (rad - 2f), center.y + sn * (rad - 2f)), if (i % 3 == 0) 2f else 1f)
            }
            drawCircle(ring, rad - 1.5f, center, style = Stroke(if (sel) 4.5f else 2.5f))
            val reach = rad - 10f
            // العجلة بقيمة صفر = زاوية صفر (الإبرة لليمين)
            val kv = if (cur.dial && hypot(knob.x, knob.y) < 0.05f) Offset(1f, 0f) else knob
            val k = Offset(center.x + kv.x * reach, center.y + kv.y * reach)
            val hot = if (dragging) Brand.SunnyOrange else ring
            if (cur.dial) {
                // إبرة العجلة: تبين زاوية العظمة
                drawLine(hot, center, k, 4f, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                drawCircle(hot, 5f, center)
                drawCircle(Color.White, 5f, k)
            } else {
                drawLine(Color(0x33FFFFFF), Offset(center.x, 6f), Offset(center.x, size.height - 6f), 1f)
                drawLine(Color(0x33FFFFFF), Offset(6f, center.y), Offset(size.width - 6f, center.y), 1f)
                drawLine(hot.copy(alpha = 0.7f), center, k, 3f)
                drawCircle(hot, if (st.ctlEdit) 6f else rad * 0.22f, k)
                drawCircle(Color.White, if (st.ctlEdit) 3f else rad * 0.09f, k)
            }
        }
        Text(ArNames.ar(c.name), fontSize = 9.sp, color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = sizeDp + 14.dp).clip(RoundedCornerShape(50)).background(Color(0xAA5B124F)).padding(horizontal = 5.dp, vertical = 1.dp))
    }
}

@Composable
private fun Joystick(st: WorkState, c: Ctl, w: Float, h: Float, density: Float) {
    val rPx = c.radius * density
    var pos by remember(c.id) { mutableStateOf(Offset(c.ux * w, c.uy * h)) }
    var moving by remember(c.id) { mutableStateOf(false) }
    if (!moving && pos != Offset(c.ux * w, c.uy * h)) pos = Offset(c.ux * w, c.uy * h)
    StickDial(st, c, (c.radius * 2).dp, Modifier.offset { IntOffset((pos.x - rPx).roundToInt(), (pos.y - rPx).roundToInt()) },
        editMove = { d -> moving = true; pos = Offset((pos.x + d.x).coerceIn(0f, w), (pos.y + d.y).coerceIn(0f, h)) },
        editEnd = { st.moveController(c.id, pos.x / w, pos.y / h); moving = false })
}

/** من مكان الإصبع لقيمة المقبض (−1..1). العجلة دايماً على الحافة (اتجاه فقط). */
private fun toKnob(p: Offset, r: Float, dial: Boolean): Offset {
    val reach = (r - 10f).coerceAtLeast(1f)
    var x = (p.x - r) / reach; var y = (p.y - r) / reach
    val d = hypot(x, y)
    if (dial) { return if (d < 1e-3f) Offset(1f, 0f) else Offset(x / d, y / d) }
    if (d > 1f) { x /= d; y /= d }
    return Offset(x, y)
}

/** شريط العصي: إظهار/تعديل المواقع/الحجم/القفل/تسجيل حالة/حذف. */
@Composable
fun ControllerBar(st: WorkState) {
    val ctls = remember(st.tick, st.panelFrame) { st.cachedControllers() }
    val sel = ctls.firstOrNull { it.id == st.selController }
    var del by remember { mutableStateOf(false) }
    var moho by remember { mutableStateOf(false) }
    val rig = remember(st.tick) { st.mohoRig() }
    val twins = remember(st.tick) { st.hasTwins() }
    Column(Modifier.fillMaxWidth().background(panelBg()).padding(horizontal = 8.dp, vertical = 2.dp)) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!rig.isEmpty || st.project.summary.bones.isNotEmpty()) AssistChip({ moho = true }, { Text(if (rig.isEmpty) "أدراج العظام" else "عظام التحكم (${rig.smart.size + rig.switches.size})", color = Color(0xFF16B8C8), fontWeight = FontWeight.Bold) })
            AssistChip({ st.speakOpen = true }, { Text("خلّيها تحچي") })
            AssistChip({ st.faceOpen = true }, { Text("تعابير") })
            if (twins) AssistChip({ st.copyToTwins() }, { Text("وزّع الحركة على كل الزوايا") })
            FilterChip(st.showControllers, { st.showControllers = !st.showControllers }, { Text("إظهار العصي") }, leadingIcon = { Icon(Ic.Joystick, panelTitle(), 16.dp) })
            FilterChip(st.ctlEdit, { st.ctlEdit = !st.ctlEdit }, { Text("ترتيب العصي") })
            AssistChip({ st.rigOp("generate_controllers", JSONObject()) { "انضافت ${(it as JSONObject).getInt("added")} عصا" } }, { Text("توليد العصي") })
            AssistChip({ st.generateBoneSticks() }, { Text("عصي لكل العظام", color = Color(0xFF16B8C8)) })
            if (ctls.any { it.kind == "bone" }) FilterChip(st.boneSticks, { st.boneSticks = !st.boneSticks }, { Text("لوحة عصي العظام") })
            if (sel != null) {
                Text(ArNames.ar(sel.name), fontWeight = FontWeight.Bold, color = panelTitle(), fontSize = 13.sp)
                AssistChip({ st.rigOp("controller_set", obj("id" to sel.id, "locked" to !sel.locked)) { null } }, { Text(if (sel.locked) "فتح القفل" else "قفل") })
                AssistChip({ st.rigOp("controller_set", obj("id" to sel.id, "visible" to false)) { null } }, { Text("إخفاء") })
                AssistChip({ st.rigOp("controller_dial", obj("id" to sel.id)) { "صارت العصا عجلة دوران كاملة 360°: لف المقبض حول الدائرة" } }, { Text("دوران 360°") })
                AssistChip({ st.recordAction(sel.id, sel.x, sel.y) }, { Text("سجّل الوضعية كحالة") })
                AssistChip({ del = true }, { Text("حذف", color = Brand.RoosterRed) })
            }
            if (ctls.any { !it.visible }) AssistChip({ ctls.filter { !it.visible }.forEach { c -> st.rigOp("controller_set", obj("id" to c.id, "visible" to true)) { null } } }, { Text("إظهار المخفية") })
        }
        if (sel != null && st.ctlEdit) LabeledSlider("الحجم", sel.radius, 28f..140f, "${sel.radius.roundToInt()}") { st.rigOp("controller_set", obj("id" to sel.id, "ui" to JSONArray(listOf(sel.ux, sel.uy, it)))) { null } }
        Text(if (st.mode == Mode.Animate) "اسحب مقبض العصا: يُسجَّل مفتاح عند الإطار ${st.panelFrame + 1}. نقرتين = رجوع للوسط." else "بوضع العظام: العصا تغيّر وضعية الراحة (بدون مفاتيح).",
            fontSize = 10.sp, color = panelMuted())
    }
    if (moho) MohoControlsDialog(st) { moho = false }
    if (del && sel != null) ConfirmDialog("حذف العصا؟", "تنحذف مفاتيحها وروابطها. تقدر تتراجع.", "حذف", onDismiss = { del = false }) {
        st.rigOp("controller_remove", obj("id" to sel.id)) { null }; st.selController = null
    }
}

// ───────────── عمليات ─────────────

fun WorkState.rigOp(method: String, args: JSONObject = JSONObject(), msg: (Any?) -> String?) = run {
    val r = project.call(method, args)
    msg(r)?.let { message = it }
}

fun WorkState.boneSet(id: Long, vararg kv: Pair<String, Any?>) = run { project.call("bone_set", obj("bone" to id, *kv)) }
fun WorkState.setPart(layer: Long, part: String) = run { project.call("set_layer_meta", obj("layer" to layer, "part" to part)) }
fun WorkState.setView(layer: Long, view: String?) = run { project.call("set_layer_meta", obj("layer" to layer, "view" to view)) }

/** بناء الهيكل بمعاينة: يُنفَّذ داخل معاملة، والمستخدم يعتمد أو يلغي. */
fun WorkState.autoBuild(replace: Boolean, needConfirm: () -> Unit) {
    try {
        project.begin()
        val r = project.call("auto_build_skeleton", obj("replace" to replace)) as JSONObject
        val rep = r.getJSONObject("report")
        val warn = rep.getJSONArray("warnings").let { w -> (0 until w.length()).map { w.getString(it) } }
        pendingBuild = buildString {
            append("النوع: ${KIND_AR[rep.getString("kind")] ?: rep.getString("kind")}\n")
            append("العظام: ${rep.getJSONArray("bones").length()} · طبقات مربوطة: ${rep.getJSONArray("bound").length()} · عصي: ${rep.getInt("controllers")}\n")
            if (rep.getJSONArray("unbound").length() > 0) append("طبقات بدون ربط: ${rep.getJSONArray("unbound").length()}\n")
            warn.forEach { append("⚠ $it\n") }
        }
        mode = Mode.Rig
    } catch (e: EngineError) {
        runCatching { project.rollback() }
        if (e.message?.startsWith("REPLACE_CONFIRM") == true) needConfirm() else message = e.message
    }
}
fun WorkState.approveBuild() = run { project.commit(); pendingBuild = null }
fun WorkState.cancelBuild() = run { project.rollback(); pendingBuild = null }

fun WorkState.autoBind() = rigOp("auto_bind_layers", JSONObject()) { r ->
    val o = r as JSONObject
    "انربطت ${o.getJSONArray("bound").length()} طبقة" + o.getJSONArray("skipped_existing").length().let { if (it > 0) " (تُركت $it طبقة مربوطة يدوياً)" else "" }
}

fun WorkState.autoWeight() = rigOp("auto_weight", obj("layer" to layerId)) { "تحسبت الأوزان لـ${(it as JSONObject).getInt("points")} نقطة" }

fun WorkState.jointTest() = run {
    val a = project.query("joint_test", JSONObject()) as JSONArray
    message = if (a.length() == 0) "فحص المفاصل: كل شي سليم ✓" else
        "فحص المفاصل: ${a.length()} ملاحظة\n" + (0 until minOf(a.length(), 8)).joinToString("\n") { "• " + a.getJSONObject(it).getString("message") }
}

fun WorkState.addControllerFor(bone: Long) = rigOp("add_controller", obj("name" to (project.summary.bones.firstOrNull { it.id == bone }?.name ?: "عصا"), "kind" to "custom", "bones" to JSONArray(listOf(bone)))) {
    showControllers = true; "انضافت عصا مربوطة بالعظمة"
}

/** عصا دوران لكل عظمة: تنرتب باللوحة اليسرى بثلاث أقسام. */
fun WorkState.generateBoneSticks() = rigOp("generate_bone_sticks", JSONObject()) {
    showControllers = true; boneSticks = true
    val n = (it as JSONObject).getInt("added")
    if (n == 0) "كل العظام عندها عصي (افتح لوحة العصي من زر العصي)" else "انضافت $n عصا: لف المقبض وتدور العظمة"
}
fun WorkState.boneSticksCount(): Int = runCatching { controllerList().count { it.kind == "bone" } }.getOrDefault(0)

/** «إضافة إطار إذا مو موجود»: خلية رسم للطبقة الحالية بهالإطار. */
fun WorkState.addFrameIfMissing() = rigOp("add_frame_if_missing", obj("layer" to layerId, "frame" to frame)) {
    if ((it as JSONObject).getBoolean("added")) "انضاف إطار رسم عند ${frame + 1}" else "الإطار ${frame + 1} موجود من قبل"
}
fun WorkState.clearAllFrames() = rigOp("clear_all_frames", JSONObject()) {
    val o = it as JSONObject
    playing = false; frame = 0
    "انحذفت كل الإطارات (${o.getInt("frames")}): المشهد صار إطار واحد. التراجع يرجعها"
}
/** زر +: إطار جديد بعد الإطار الحالي (والي بعده يتأخر). */
fun WorkState.insertFrame() = rigOp("insert_frame", obj("frame" to frame)) {
    playing = false; frame += 1
    "انضاف إطار؛ صارت ${(it as JSONObject).getInt("frames")}"
}
/** زر −: يحذف الإطار الي واقف عليه. */
fun WorkState.deleteFrame() = rigOp("delete_frame", obj("frame" to frame)) {
    val n = (it as JSONObject).getInt("frames")
    playing = false; frame = frame.coerceAtMost(n - 1)
    "انحذف الإطار؛ بقت $n"
}

fun WorkState.dragController(id: Long, k: Offset) {
    runCatching { project.call("controller_drag", obj("id" to id, "x" to k.x.toDouble(), "y" to k.y.toDouble()), touch = false) }
    live()
}

fun WorkState.releaseController(id: Long, k: Offset) = run {
    project.call("controller_release", obj("id" to id, "x" to k.x.toDouble(), "y" to k.y.toDouble(), "key" to (mode == Mode.Animate), "frame" to frame))
}

fun WorkState.moveController(id: Long, ux: Float, uy: Float) = run {
    val c = controllerList().firstOrNull { it.id == id } ?: return@run
    project.call("controller_set", obj("id" to id, "ui" to JSONArray(listOf(ux.toDouble(), uy.toDouble(), c.radius.toDouble()))))
}

fun WorkState.recordAction(id: Long, x: Float, y: Float) = rigOp("record_action", obj("id" to id, "frame" to frame, "at" to JSONArray(listOf(x.toDouble(), y.toDouble())))) {
    "انحفظت الوضعية كحالة للعصا (${(it as JSONObject).getInt("channels")} قناة)"
}

/** ترتيب الطبقة المتحرك: تقديم أو تأخير الطبقة من هذا الإطار. */
fun WorkState.layerOrderKey(layer: Long, z: Float) = rigOp("layer_order_key", obj("layer" to layer, "frame" to frame, "z" to z.toDouble())) { null }
