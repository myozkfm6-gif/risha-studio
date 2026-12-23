package com.risha.studio.workspace

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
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
    val part: String?, val layers: List<Long>, val children: Int,
)
data class TreeLayer(val id: Long, val name: String, val part: String?, val view: String?, val bones: List<Long>, val rigid: Boolean)
data class SkeletonTree(val character: String?, val bones: List<TreeBone>, val layers: List<TreeLayer>)

data class Ctl(
    val id: Long, val name: String, val kind: String, val x: Float, val y: Float,
    val ux: Float, val uy: Float, val radius: Float, val visible: Boolean, val locked: Boolean,
    val keyed: Boolean, val bindings: Int, val actions: Int,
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
                b.strOrNull("part"), b.getJSONArray("layers").longs(), b.optInt("children"))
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

fun WorkState.controllerList(): List<Ctl> {
    val a = project.query("controllers", obj("frame" to frame.toDouble())) as JSONArray
    return (0 until a.length()).map { i ->
        val c = a.getJSONObject(i)
        val v = c.getJSONArray("value"); val ui = c.getJSONArray("ui")
        Ctl(c.getLong("id"), c.getString("name"), c.getString("kind"), v.getDouble(0).toFloat(), v.getDouble(1).toFloat(),
            ui.getDouble(0).toFloat(), ui.getDouble(1).toFloat(), ui.getDouble(2).toFloat(), c.getBoolean("visible"), c.getBoolean("locked"),
            c.getBoolean("keyed"), c.getInt("bindings"), c.getInt("actions"))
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
    "front" to "أمام", "front_3q_r" to "ثلاثة أرباع يمين", "side_r" to "جانب يمين", "back_3q_r" to "خلف ثلاثة أرباع يمين",
    "back" to "خلف", "back_3q_l" to "خلف ثلاثة أرباع يسار", "side_l" to "جانب يسار", "front_3q_l" to "ثلاثة أرباع يسار",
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
    val tree = remember(st.tick) { runCatching { st.skeletonTree() }.getOrNull() }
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
        if (tree == null || tree.bones.isEmpty()) {
            Text("ماكو عظام بعد. ارسم كل جزء بطبقة (رأس، جسم، ذراع يمين…) ثم اضغط «بناء تلقائي»، أو استعمل أداة إضافة عظمة.",
                fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.padding(vertical = 8.dp))
        } else {
            Text("${tree.bones.size} عظمة · النوع: ${KIND_AR[tree.character] ?: "تلقائي"}", fontSize = 11.sp, color = Brand.Muted, modifier = Modifier.padding(vertical = 4.dp))
            Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
                tree.bones.forEach { b ->
                    val sel = b.id == st.selBone
                    Row(Modifier.fillMaxWidth().padding(start = (b.depth * 12).coerceAtMost(96).dp, top = 2.dp).clip(RoundedCornerShape(10.dp))
                        .background(if (sel) Color(0x22FF8A1E) else Color.White).border(1.dp, if (sel) Brand.SunnyOrange else Brand.Line, RoundedCornerShape(10.dp))
                        .clickable { st.selBone = b.id }.padding(horizontal = 6.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Icon(Ic.Bone, if (b.hidden) Brand.Muted else Brand.VividPurple, 14.dp)
                        Spacer(Modifier.width(4.dp))
                        Column(Modifier.weight(1f)) {
                            Text(b.name, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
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
                    AssistChip({ st.rigOp("bind_layer_to", obj("layer" to st.layerId, "bones" to JSONArray(listOf(id)))) { "انربطت الطبقة بـ${b.name}" } }, { Text("اربط الطبقة الحالية") })
                    AssistChip({ st.addControllerFor(id) }, { Text("عصا لهذي العظمة") })
                }
            }
        }
    }
    if (confirmReplace) ConfirmDialog("استبدال الهيكل الحالي؟", "يوجد هيكل وربط يدوي. البناء التلقائي يستبدلهم (تقدر تتراجع بعدين).", "استبدال",
        onDismiss = { confirmReplace = false }) { confirmReplace = false; st.autoBuild(true) {} }
    rename?.let { b ->
        var n by remember(b.id) { mutableStateOf(b.name) }
        AlertDialog(onDismissRequest = { rename = null }, title = { Text("اسم العظمة") }, text = { OutlinedTextField(n, { n = it }, singleLine = true) },
            confirmButton = { TextButton({ st.boneSet(b.id, "name" to n.take(60)); rename = null }) { Text("حفظ") } },
            dismissButton = { TextButton({ rename = null }) { Text("إلغاء") } })
    }
}

// ───────────── لوحة فهم الشخصية ─────────────

@Composable
fun CharacterPanel(st: WorkState, onClose: () -> Unit) {
    val an = remember(st.tick) { runCatching { st.analyzeCharacter() }.getOrNull() }
    val tree = remember(st.tick) { runCatching { st.skeletonTree() }.getOrNull() }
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
                Row(Modifier.fillMaxWidth().padding(vertical = 2.dp).clip(RoundedCornerShape(10.dp)).background(if (amb) Color(0x22F43D4E) else Color.White)
                    .border(1.dp, if (amb) Brand.RoosterRed else Brand.Line, RoundedCornerShape(10.dp)).clickable { pick = p }.padding(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(p.name, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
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
    val sets = remember(st.tick, st.frame) { runCatching { st.viewSets() }.getOrDefault(emptyList()) }
    val tree = remember(st.tick) { runCatching { st.skeletonTree() }.getOrNull() }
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
                Text("${vs.name} · الزاوية الآن ${vs.yaw.roundToInt()}°", fontWeight = FontWeight.Bold, fontSize = 13.sp, color = Brand.DeepPurple, modifier = Modifier.padding(top = 6.dp))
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

/** طبقة العصي: كل عصا دائرة بمقبض. السحب = تحريك حي، الإفلات = أمر حقيقي (مفتاح بوضع التحريك). */
@Composable
fun JoystickOverlay(st: WorkState, modifier: Modifier = Modifier) {
    if (!st.showControllers) return
    val ctls = remember(st.tick, st.frame) { runCatching { st.controllerList() }.getOrDefault(emptyList()) }
    var box by remember { mutableStateOf(androidx.compose.ui.unit.IntSize.Zero) }
    val dens = LocalDensity.current
    // مواقع العصي محفوظة كنسبة من يسار اللوحة: نثبّت الاتجاه حتى ما تنعكس بالواجهة العربية
    CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Ltr) {
        Box(modifier.fillMaxSize().onSizeChanged { box = it }) {
            if (box.width == 0) return@Box
            ctls.filter { it.visible }.forEach { c -> Joystick(st, c, box.width.toFloat(), box.height.toFloat(), dens.density) }
        }
    }
}

@Composable
private fun Joystick(st: WorkState, c: Ctl, w: Float, h: Float, density: Float) {
    val rPx = c.radius * density
    var knob by remember(c.id, c.x, c.y) { mutableStateOf(Offset(c.x, c.y)) }
    var pos by remember(c.id, c.ux, c.uy) { mutableStateOf(Offset(c.ux * w, c.uy * h)) }
    var dragging by remember { mutableStateOf(false) }
    val sel = st.selController == c.id
    val ring = if (c.locked) Brand.Muted else if (c.keyed) Brand.SunnyOrange else Brand.VividPurple
    Column(Modifier.offset { IntOffset((pos.x - rPx).roundToInt(), (pos.y - rPx).roundToInt()) }, horizontalAlignment = Alignment.CenterHorizontally) {
        Canvas(Modifier.size((c.radius * 2).dp).pointerInput(c.id, st.ctlEdit, st.mode, c.locked) {
            if (st.ctlEdit) {
                detectDragGestures(onDragEnd = { st.moveController(c.id, pos.x / w, pos.y / h) }) { ch, d -> ch.consume(); pos = Offset((pos.x + d.x).coerceIn(0f, w), (pos.y + d.y).coerceIn(0f, h)) }
            } else if (!c.locked) {
                detectDragGestures(
                    onDragStart = { p -> dragging = true; st.selController = c.id; knob = toKnob(p, rPx); st.dragController(c.id, knob) },
                    onDragEnd = { dragging = false; st.releaseController(c.id, knob) },
                    onDragCancel = { dragging = false; st.releaseController(c.id, knob) },
                ) { ch, _ -> ch.consume(); knob = toKnob(ch.position, rPx); st.dragController(c.id, knob) }
            }
        }.pointerInput(c.id, "tap") {
            detectTapGestures(onTap = { st.selController = c.id }, onDoubleTap = { if (!c.locked) { st.dragController(c.id, Offset.Zero); st.releaseController(c.id, Offset.Zero) } })
        }) {
            val center = Offset(size.width / 2, size.height / 2)
            drawCircle(Color(0x66FFFFFF), size.minDimension / 2, center)
            drawCircle(ring, size.minDimension / 2 - 2f, center, style = Stroke(if (sel) 5f else 3f))
            drawLine(Color(0x335B124F), Offset(center.x, 4f), Offset(center.x, size.height - 4f), 1.5f)
            drawLine(Color(0x335B124F), Offset(4f, center.y), Offset(size.width - 4f, center.y), 1.5f)
            val k = Offset(center.x + knob.x * (size.minDimension / 2 - 10f), center.y + knob.y * (size.minDimension / 2 - 10f))
            drawLine(ring.copy(alpha = 0.6f), center, k, 3f)
            drawCircle(if (dragging) Brand.SunnyOrange else ring, if (st.ctlEdit) 6f else 14f, k)
            drawCircle(Color.White, if (st.ctlEdit) 3f else 6f, k)
        }
        Text(c.name, fontSize = 10.sp, color = Color.White, maxLines = 1,
            modifier = Modifier.clip(RoundedCornerShape(50)).background(Color(0xAA5B124F)).padding(horizontal = 6.dp, vertical = 1.dp))
    }
}

private fun toKnob(p: Offset, r: Float): Offset {
    var x = (p.x - r) / (r - 10f); var y = (p.y - r) / (r - 10f)
    val d = hypot(x, y)
    if (d > 1f) { x /= d; y /= d }
    return Offset(x, y)
}

/** شريط العصي: إظهار/تعديل المواقع/الحجم/القفل/تسجيل حالة/حذف. */
@Composable
fun ControllerBar(st: WorkState) {
    val ctls = remember(st.tick, st.frame) { runCatching { st.controllerList() }.getOrDefault(emptyList()) }
    val sel = ctls.firstOrNull { it.id == st.selController }
    var del by remember { mutableStateOf(false) }
    var moho by remember { mutableStateOf(false) }
    val rig = remember(st.tick) { st.mohoRig() }
    Column(Modifier.fillMaxWidth().background(panelBg()).padding(horizontal = 8.dp, vertical = 2.dp)) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!rig.isEmpty) AssistChip({ moho = true }, { Text("عظام التحكم (${rig.smart.size + rig.switches.size})", color = Color(0xFF16B8C8), fontWeight = FontWeight.Bold) })
            FilterChip(st.showControllers, { st.showControllers = !st.showControllers }, { Text("إظهار العصي") }, leadingIcon = { Icon(Ic.Joystick, panelTitle(), 16.dp) })
            FilterChip(st.ctlEdit, { st.ctlEdit = !st.ctlEdit }, { Text("ترتيب العصي") })
            AssistChip({ st.rigOp("generate_controllers", JSONObject()) { "انضافت ${(it as JSONObject).getInt("added")} عصا" } }, { Text("توليد العصي") })
            if (sel != null) {
                Text(sel.name, fontWeight = FontWeight.Bold, color = panelTitle(), fontSize = 13.sp)
                AssistChip({ st.rigOp("controller_set", obj("id" to sel.id, "locked" to !sel.locked)) { null } }, { Text(if (sel.locked) "فتح القفل" else "قفل") })
                AssistChip({ st.rigOp("controller_set", obj("id" to sel.id, "visible" to false)) { null } }, { Text("إخفاء") })
                AssistChip({ st.rigOp("controller_dial", obj("id" to sel.id)) { "صارت العصا عجلة دوران كاملة 360°: لف المقبض حول الدائرة" } }, { Text("دوران 360°") })
                AssistChip({ st.recordAction(sel.id, sel.x, sel.y) }, { Text("سجّل الوضعية كحالة") })
                AssistChip({ del = true }, { Text("حذف", color = Brand.RoosterRed) })
            }
            if (ctls.any { !it.visible }) AssistChip({ ctls.filter { !it.visible }.forEach { c -> st.rigOp("controller_set", obj("id" to c.id, "visible" to true)) { null } } }, { Text("إظهار المخفية") })
        }
        if (sel != null && st.ctlEdit) LabeledSlider("الحجم", sel.radius, 28f..140f, "${sel.radius.roundToInt()}") { st.rigOp("controller_set", obj("id" to sel.id, "ui" to JSONArray(listOf(sel.ux, sel.uy, it)))) { null } }
        Text(if (st.mode == Mode.Animate) "اسحب مقبض العصا: يُسجَّل مفتاح عند الإطار ${st.frame + 1}. نقرتين = رجوع للوسط." else "بوضع العظام: العصا تغيّر وضعية الراحة (بدون مفاتيح).",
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
