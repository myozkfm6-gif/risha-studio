package com.risha.studio.workspace

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalLayoutDirection
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

/** استعلام بدون ما ينسجل، ويرجع مصفوفة فاضية إذا فشل. */
private fun WorkState.list(method: String, args: JSONObject = JSONObject()): JSONArray =
    runCatching { project.query(method, args) as? JSONArray }.getOrNull() ?: JSONArray()

private fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

/** أمر يعدّل المشروع (ينرجع بالتراجع) ويحدّث الرسم. */
private fun WorkState.op(method: String, args: JSONObject, done: String? = null): Boolean =
    run { project.call(method, args); redraw(); done?.let { message = it } }

// ------------------------------------------------------------------ حالة العظام

/** لوحة «حالة العظام»: شجرة الأب والأبناء، عين لكل عظمة ومجموعة. الإخفاء بصري بس. */
@Composable
fun BoneStatusPanel(st: WorkState, only: Set<Long>?, modifier: Modifier, onClose: () -> Unit) {
    val rows = remember(st.tick, only) { st.list("bone_status").objects().filter { only == null || it.getLong("id") in only } }
    var closed by remember { mutableStateOf(setOf<String>()) }
    fun hide(ids: List<Long>, hidden: Boolean) { if (ids.isNotEmpty()) st.op("drawer_hide", obj("bones" to JSONArray(ids), "hide" to hidden)) }
    // المجموعة: الدرج أو الطرف إن وجد، وإلا اسم الشخصية
    fun groupOf(o: JSONObject): String = o.optString("group").takeIf { it.isNotEmpty() && it != "null" } ?: o.getString("root_name")
    val groups = remember(rows) { rows.groupBy { groupOf(it) } }
    // العظمة الي أبوها مطوي ما تنعرض
    val parents = remember(rows) { rows.associate { it.getLong("id") to it.optLong("parent", 0L) } }
    fun folded(id: Long): Boolean {
        var p = parents[id] ?: 0L; var n = 0
        while (p != 0L && n++ < 64) { if ("b$p" in closed) return true; p = parents[p] ?: 0L }
        return false
    }
    Column(modifier.background(Pro.Bar)) {
        Row(Modifier.fillMaxWidth().height(28.dp).background(Pro.Bar2).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            SmallIcon(Ic.Close, "إغلاق") { onClose() }
            Text("حالة العظام (${rows.count { !it.getBoolean("hidden") }}/${rows.size})", fontSize = 11.sp, color = Pro.Text, textAlign = TextAlign.End, modifier = Modifier.weight(1f))
            Icon(Ic.Tree, Pro.Dim, 14.dp)
        }
        Row(Modifier.fillMaxWidth().padding(4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Chip("إظهار الكل", Modifier.weight(1f)) { hide(rows.map { it.getLong("id") }, false) }
            Chip("إخفاء الكل", Modifier.weight(1f)) { hide(rows.map { it.getLong("id") }, true) }
        }
        Row(Modifier.fillMaxWidth().clickable { st.allBones = !st.allBones; st.touch() }.padding(horizontal = 8.dp, vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
            Checkbox(st.allBones, null, Modifier.size(20.dp))
            Text("بالمشهد: كل العظام (مو بس عظام التحكم)", fontSize = 10.sp, color = Pro.Dim, textAlign = TextAlign.End, modifier = Modifier.weight(1f))
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            groups.forEach { (g, bones) ->
                item(key = "g$g") {
                    val shown = bones.count { !it.getBoolean("hidden") }
                    Row(Modifier.fillMaxWidth().height(28.dp).background(Pro.Bar2).clickable { closed = if ("g$g" in closed) closed - "g$g" else closed + "g$g" }.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        SmallIcon(if (shown == 0) Ic.EyeOff else Ic.Eye, "عين المجموعة $g") { hide(bones.map { it.getLong("id") }, shown > 0) }
                        Text("${ArNames.ar(g)}  $shown/${bones.size}", fontSize = 11.sp, color = Pro.Text, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.End, modifier = Modifier.weight(1f))
                        Spacer(Modifier.width(4.dp))
                        Icon(if ("g$g" in closed) Ic.Back else Ic.Down, Pro.Dim, 12.dp)
                    }
                }
                if ("g$g" !in closed) items(bones.filter { !folded(it.getLong("id")) }, key = { it.getLong("id") }) { o ->
                    val id = o.getLong("id"); val hidden = o.getBoolean("hidden"); val kids = o.getInt("children")
                    Row(Modifier.fillMaxWidth().height(28.dp).background(if (st.selBone == id) Pro.Selected else Color.Transparent).clickable { st.selBone = id; st.redraw() }
                        .padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        SmallIcon(if (hidden) Ic.EyeOff else Ic.Eye, (if (hidden) "أظهر " else "أخفي ") + o.getString("name")) { hide(listOf(id), !hidden) }
                        Text(ArNames.ar(o.getString("name")), fontSize = 11.sp, color = if (hidden) Pro.Dim else Pro.Text, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.End, modifier = Modifier.weight(1f))
                        if (kids > 0) SmallIcon(if ("b$id" in closed) Ic.Back else Ic.Down, "اطوِ الأبناء") { closed = if ("b$id" in closed) closed - "b$id" else closed + "b$id" }
                        else Spacer(Modifier.width(22.dp))
                        Spacer(Modifier.width((o.getInt("depth").coerceAtMost(8) * 9).dp))
                    }
                }
            }
        }
        Text("الإخفاء يشيل العظمة من العين بس: حركتها وربطها يبقن.", fontSize = 9.sp, color = Pro.Dim, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(4.dp))
    }
}

// ------------------------------------------------------------------ عناصر صغيرة

@Composable
private fun SmallIcon(ic: Ic, label: String, onClick: () -> Unit) =
    Box(Modifier.size(24.dp).clip(RoundedCornerShape(3.dp)).clickable(onClick = onClick).semantics { contentDescription = com.risha.studio.ui.tr(label) }, contentAlignment = Alignment.Center) { Icon(ic, Pro.Text, 15.dp) }

@Composable
private fun Chip(label: String, modifier: Modifier = Modifier, selected: Boolean = false, enabled: Boolean = true, onClick: () -> Unit) =
    Box(modifier.height(28.dp).clip(RoundedCornerShape(4.dp)).background(if (selected) Pro.Selected else Pro.Bar2)
        .border(1.dp, if (selected) Pro.Accent else Pro.Line, RoundedCornerShape(4.dp)).clickable(enabled = enabled, onClick = onClick).padding(horizontal = 9.dp), contentAlignment = Alignment.Center) {
        Text(label, fontSize = 11.sp, color = if (enabled) Pro.Text else Pro.Dim, maxLines = 1)
    }

@Composable
private fun Chips(content: @Composable RowScope.() -> Unit) =
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically, content = content)

@Composable
private fun Title(t: String) = Text(t, fontSize = 12.sp, color = Pro.Accent, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 3.dp))

@Composable
private fun Note(t: String) = Text(t, fontSize = 10.sp, color = Pro.Dim, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth())

@Composable
private fun Amount(label: String, value: Float, range: ClosedFloatingPointRange<Float>, text: String = "%.2f".format(value), done: () -> Unit = {}, set: (Float) -> Unit) =
    Row(Modifier.fillMaxWidth().height(30.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, fontSize = 10.sp, color = Pro.Dim, modifier = Modifier.width(48.dp))
        Slider(value, set, valueRange = range, onValueChangeFinished = done, modifier = Modifier.weight(1f).semantics { contentDescription = com.risha.studio.ui.tr(label) })
        Text(label, fontSize = 11.sp, color = Pro.Text, textAlign = TextAlign.End, modifier = Modifier.width(96.dp))
    }

/** قائمة منسدلة بسيطة: (معرّف، اسم). */
@Composable
private fun Pick(label: String, options: List<Pair<Long, String>>, value: Long?, onPick: (Long) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        Chip("${com.risha.studio.ui.tr(label)}: ${com.risha.studio.ui.tr(options.firstOrNull { it.first == value }?.second ?: "اختار")} ▾") { open = true }
        DropdownMenu(open, { open = false }, modifier = Modifier.heightIn(max = 260.dp)) {
            options.forEach { (id, name) -> DropdownMenuItem({ Text(name, fontSize = 12.sp) }, { open = false; onPick(id) }) }
        }
    }
}

private fun boneOptions(st: WorkState) = st.project.summary.bones.map { it.id to ArNames.ar(it.name) }
private fun layerOptions(st: WorkState, kind: String? = null) = st.project.summary.layers.filter { kind == null || it.kind == kind }.map { it.id to it.name }

/** معاينة الإطار الحالي (بدون كاميرا) ويا رسم فوقها ولمس بإحداثيات المشروع. */
@Composable
private fun Stage(st: WorkState, modifier: Modifier, key: Any?, overlay: androidx.compose.ui.graphics.drawscope.DrawScope.((Float, Float) -> Offset, Float) -> Unit,
                  onDown: (Float, Float) -> Unit, onMove: (Float, Float) -> Unit, onUp: (Float, Float) -> Unit) {
    var size by remember { mutableStateOf(IntSize.Zero) }
    val renderer = remember { Renderer() }
    val s = st.project.summary
    val k = if (size.width == 0) 1f else minOf(size.width.toFloat() / s.width, size.height.toFloat() / s.height)
    val dx = (size.width - s.width * k) / 2; val dy = (size.height - s.height * k) / 2
    val bmp = remember(st.tick, st.frame, key, size) {
        if (size.width == 0) null else runCatching {
            val a = st.project.query("pro_preview", obj("frame" to st.frame)) as JSONArray
            val list = FloatArray(a.length()) { a.getDouble(it).toFloat() }
            val b = Bitmap.createBitmap((s.width * k).toInt().coerceAtLeast(1), (s.height * k).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            val c = android.graphics.Canvas(b); c.drawColor(s.background); c.scale(k, k)
            renderer.draw(c, list, st.project::bitmap)
            b.asImageBitmap()
        }.getOrNull()
    }
    val down by rememberUpdatedState(onDown); val move by rememberUpdatedState(onMove); val up by rememberUpdatedState(onUp)
    Canvas(modifier.background(Pro.Stage).onSizeChanged { size = it }.pointerInput(k, dx, dy) {
        awaitEachGesture {
            val d = awaitFirstDown()
            fun x(o: Offset) = (o.x - dx) / k
            fun y(o: Offset) = (o.y - dy) / k
            down(x(d.position), y(d.position))
            var last = d.position
            while (true) {
                val e = awaitPointerEvent()
                val c = e.changes.firstOrNull { it.id == d.id } ?: break
                if (!c.pressed) break
                last = c.position; move(x(last), y(last)); c.consume()
            }
            up(x(last), y(last))
        }
    }) {
        bmp?.let { drawImage(it, Offset(dx, dy)) }
        overlay({ x, y -> Offset(dx + x * k, dy + y * k) }, k)
    }
}

private fun heat(w: Float): Color = when {
    w <= 0.001f -> Color(0xAA3A4A88)
    w < 0.5f -> Color(0f, 0.4f + w, 1f - w)
    else -> Color(1f, 1f - (w - 0.5f) * 1.6f, 0f)
}

// ------------------------------------------------------------------ أدوات الاستوديو

private val TABS = listOf("الأوزان", "شبكة الصورة", "المشوهات", "IK و FK", "القيود والحركة", "العصي والتبديل", "طبقات الحركة", "المنحنيات", "الحلقات والمزيد")

/** لوحة الأدوات المتقدمة فوق الشاشة (بنفس النافذة حتى يشتغل الماوس المتحرك). */
@Composable
fun StudioTools(st: WorkState, onClose: () -> Unit) {
    var tab by rememberSaveableTab()
    androidx.activity.compose.BackHandler { onClose() }
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr, LocalContentColor provides Pro.Text) {
        Column(Modifier.fillMaxSize().background(Pro.Bg).systemBarsPadding().pointerInput(Unit) { awaitEachGesture { awaitFirstDown(requireUnconsumed = false) } }) {
            Row(Modifier.fillMaxWidth().height(34.dp).background(Pro.Bar).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                SmallIcon(Ic.Close, "إغلاق أدوات الاستوديو") { onClose() }
                SmallIcon(Ic.Undo, "تراجع") { st.run { st.project.undo(); st.redraw() } }
                SmallIcon(Ic.Redo, "إعادة") { st.run { st.project.redo(); st.redraw() } }
                SmallIcon(Ic.Back, "إطار قبل") { st.frame = (st.frame - 1).coerceAtLeast(0) }
                Text("إطار ${st.frame}", fontSize = 11.sp, color = Pro.Accent)
                SmallIcon(Ic.Arrow, "إطار بعد") { st.frame = (st.frame + 1).coerceAtMost(st.project.summary.frames - 1) }
                Slider(st.frame.toFloat(), { st.frame = it.roundToInt() }, valueRange = 0f..(st.project.summary.frames - 1).coerceAtLeast(1).toFloat(), modifier = Modifier.weight(1f).padding(horizontal = 8.dp))
                Text("أدوات الاستوديو", fontSize = 12.sp)
            }
            Row(Modifier.fillMaxWidth().background(Pro.Bar2).horizontalScroll(rememberScrollState()).padding(4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TABS.forEachIndexed { i, t -> Chip(t, selected = tab == i) { tab = i } }
            }
            st.message?.let { m -> Text(m, fontSize = 11.sp, color = Color.White, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().background(Color(0xFF7A3B36)).clickable { st.message = null }.padding(4.dp)) }
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when (tab) {
                    0 -> WeightsTab(st)
                    1 -> MeshTab(st)
                    2 -> Scrolling { DeformerTab(st) }
                    3 -> Scrolling { IkTab(st) }
                    4 -> Scrolling { ConstraintTab(st) }
                    5 -> Scrolling { StickTab(st) }
                    6 -> Scrolling { LayersTab(st) }
                    7 -> GraphTab(st)
                    else -> Scrolling { MoreTab(st) }
                }
            }
        }
    }
}

private var lastTab = 0
@Composable
private fun rememberSaveableTab(): MutableState<Int> {
    val s = remember { mutableIntStateOf(lastTab) }
    SideEffect { lastTab = s.intValue }
    return s
}

@Composable
private fun Scrolling(content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 10.dp, vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(5.dp), content = content)

@Composable
private fun WeightsTab(st: WorkState) {
    var layer by remember { mutableStateOf<Long?>(st.layerId) }
    var bone by remember { mutableStateOf(st.selBone ?: st.project.summary.bones.firstOrNull()?.id) }
    var radius by remember { mutableFloatStateOf(st.project.summary.width / 14f) }
    var strength by remember { mutableFloatStateOf(0.25f) }
    var erase by remember { mutableStateOf(false) }
    var finger by remember { mutableStateOf<Pair<Float, Float>?>(null) }
    val map = remember(st.tick, st.frame, layer, bone) {
        if (layer == null || bone == null) emptyList() else {
            val a = st.list("weight_map", obj("layer" to layer, "bone" to bone, "frame" to st.frame))
            (0 until a.length()).map { val p = a.getJSONArray(it); Triple(p.getDouble(0).toFloat(), p.getDouble(1).toFloat(), p.getDouble(2).toFloat()) }
        }
    }
    var last by remember { mutableStateOf<Pair<Float, Float>?>(null) }
    fun dab(x: Float, y: Float) {
        finger = x to y
        val l = layer ?: return; val b = bone ?: return
        if (last?.let { hypot(it.first - x, it.second - y) < radius * 0.35f } == true) return
        last = x to y
        st.op("paint_weights", obj("layer" to l, "bone" to b, "frame" to st.frame, "x" to x, "y" to y, "radius" to radius, "strength" to if (erase) -strength else strength))
    }
    Column(Modifier.fillMaxSize()) {
        Stage(st, Modifier.weight(1f).fillMaxWidth(), bone to layer, { at, k ->
            map.forEach { (x, y, w) -> drawCircle(heat(w), 4.5f, at(x, y)) }
            finger?.let { drawCircle(Color.White, radius * k, at(it.first, it.second), style = Stroke(2f)) }
        }, { x, y -> st.run { st.project.begin() }; last = null; dab(x, y) }, ::dab, { _, _ -> st.run { st.project.commit() }; finger = null })
        Column(Modifier.fillMaxWidth().background(Pro.Bar).padding(6.dp)) {
            Chips {
                Pick("الطبقة", layerOptions(st), layer) { layer = it }
                Pick("العظمة", boneOptions(st), bone) { bone = it; st.selBone = it }
                Chip("إضافة وزن", selected = !erase) { erase = false }
                Chip("تقليل وزن", selected = erase) { erase = true }
                Chip("تنعيم") { layer?.let { st.op("weights_op", obj("layer" to it, "op" to "smooth"), "تنعمت الأوزان") } }
                Chip("تطبيع") { layer?.let { st.op("weights_op", obj("layer" to it, "op" to "normalize"), "تم التطبيع") } }
                Chip("مرآة يمين") { layer?.let { st.op("weights_op", obj("layer" to it, "op" to "mirror"), "انعكست الأوزان") } }
            }
            Amount("حجم الفرشاة", radius, 8f..st.project.summary.width / 4f, "${radius.roundToInt()}") { radius = it }
            Amount("قوة الطلاء", strength, 0.05f..1f) { strength = it }
        }
    }
}

@Composable
private fun MeshTab(st: WorkState) {
    val images = layerOptions(st, "image")
    var layer by remember { mutableStateOf(images.firstOrNull { it.first == st.layerId }?.first ?: images.firstOrNull()?.first) }
    var mode by remember { mutableStateOf("drag") }
    val mesh = remember(st.tick, st.frame, layer) { layer?.let { runCatching { st.project.query("mesh_points", obj("layer" to it, "frame" to st.frame)) as? JSONObject }.getOrNull() } }
    val pts = remember(mesh) { mesh?.getJSONArray("points")?.let { a -> (0 until a.length()).map { val p = a.getJSONArray(it); p.getDouble(0).toFloat() to p.getDouble(1).toFloat() } } ?: emptyList() }
    var grab by remember { mutableStateOf<Int?>(null) }
    var start by remember { mutableStateOf(0f to 0f) }
    var now by remember { mutableStateOf<Pair<Float, Float>?>(null) }
    fun near(x: Float, y: Float) = pts.indices.minByOrNull { hypot(pts[it].first - x, pts[it].second - y) }
    Column(Modifier.fillMaxSize()) {
        Stage(st, Modifier.weight(1f).fillMaxWidth(), layer, { at, _ ->
            val cols = (mesh?.optInt("cols") ?: 0) + 1
            val moved = grab?.let { g -> now?.let { g to it } }
            fun p(i: Int) = if (moved?.first == i) at(moved.second.first, moved.second.second) else at(pts[i].first, pts[i].second)
            val rigid = mesh?.optJSONArray("rigid")
            if (cols > 1) pts.indices.forEach { i ->
                if ((i + 1) % cols != 0) drawLine(Color(0xAA16B8C8), p(i), p(i + 1), 1.2f)
                if (i + cols < pts.size) drawLine(Color(0xAA16B8C8), p(i), p(i + cols), 1.2f)
                drawCircle(if ((rigid?.optDouble(i) ?: 0.0) > 0.5) Pro.Accent else Color.White, 4.5f, p(i))
            }
        }, { x, y ->
            val l = layer
            if (l != null && pts.isNotEmpty()) when (mode) {
                "drag" -> { grab = near(x, y); start = x to y; now = grab?.let { pts[it] } }
                "pin" -> near(x, y)?.let { st.op("mesh_pin", obj("layer" to l, "index" to it)) }
                else -> st.op("mesh_line", obj("layer" to l, "frame" to st.frame, "x" to x, "y" to y, "axis" to if (mode.startsWith("col")) "col" else "row", "remove" to mode.endsWith("-")))
            }
        }, { x, y -> grab?.let { g -> now = pts[g].first + x - start.first to pts[g].second + y - start.second } }, { x, y ->
            val g = grab; val l = layer
            if (g != null && l != null && hypot(x - start.first, y - start.second) > 0.5f) st.op("mesh_move", obj("layer" to l, "frame" to st.frame, "index" to g, "dx" to x - start.first, "dy" to y - start.second))
            grab = null; now = null
        })
        Column(Modifier.fillMaxWidth().background(Pro.Bar).padding(6.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            if (images.isEmpty()) Note("هاي الأدوات لطبقات الصور. استورد صورة أول.")
            Chips {
                Pick("طبقة الصورة", images, layer) { layer = it }
                Chip("سوّي شبكة") { layer?.let { st.op("mesh_bind", obj("layer" to it, "cols" to 8, "rows" to 8), "انسوت الشبكة وانربطت بالعظام") } }
                Chip("كثافة متكيفة") { layer?.let { st.op("mesh_adaptive", obj("layer" to it), "زادت النقاط عند المفاصل") } }
                Chip("رتّب النقاط") { layer?.let { st.op("mesh_relax", obj("layer" to it)) } }
            }
            Chips {
                listOf("drag" to "اسحب نقطة", "pin" to "ثبّت نقطة", "col+" to "أضف خط عمودي", "row+" to "أضف خط أفقي", "col-" to "احذف خط عمودي", "row-" to "احذف خط أفقي")
                    .forEach { (m, t) -> Chip(t, selected = mode == m) { mode = m } }
            }
        }
    }
}

@Composable
private fun DeformerTab(st: WorkState) {
    val all = remember(st.tick) { st.list("deformer_list").objects() }
    var layer by remember { mutableStateOf<Long?>(st.layerId) }
    val cur = all.firstOrNull { it.getLong("id") == layer }
    Title("تسلسل المشوهات")
    Note("قفص الطبقة «الأب» يشوّه الطبقة الابن هم: قفص الراس يحرك العيون والفم وياه.")
    Chips { Pick("الطبقة", all.map { it.getLong("id") to it.getString("name") }, layer) { layer = it } }
    if (cur == null) return
    val id = cur.getLong("id")
    Chips {
        if (cur.getBoolean("cage")) Chip("القفص موجود", selected = true) {} else Chip("سوّي قفص لهالطبقة") { st.op("lattice_add", obj("layer" to id, "frame" to st.frame, "cols" to 3, "rows" to 3), "انسوى القفص: حرّك نقاطه من أدوات المختبر") }
        Pick("المشوه الأب", listOf(0L to "بدون") + all.filter { it.getBoolean("cage") && it.getLong("id") != id }.map { it.getLong("id") to it.getString("name") }, cur.getLong("under")) {
            st.op("deformer_set", obj("layer" to id, "under" to it))
        }
    }
    if (cur.getBoolean("cage")) {
        var k by remember(id, st.tick) { mutableFloatStateOf(cur.getDouble("strength").toFloat()) }
        Amount("قوة المشوه", k, 0f..2f, done = { st.op("deformer_set", obj("layer" to id, "strength" to k)) }) { k = it }
    }
    all.filter { it.getLong("under") != 0L }.forEach { o -> Note("${o.getString("name")} ← ${all.firstOrNull { it.getLong("id") == o.getLong("under") }?.getString("name") ?: "؟"}") }
}

@Composable
private fun IkTab(st: WorkState) {
    var bone by remember { mutableStateOf(st.selBone) }
    val chains = remember(st.tick, st.frame) { st.list("ik_list", obj("frame" to st.frame)).objects() }
    val pins = remember(st.tick) { st.list("pins").objects().map { it.getLong("bone") }.toSet() }
    Title("تبديل IK و FK")
    Note("اختار العظمة السفلى (ساعد أو ساق) وسوّي IK. التبديل ينحط بالإطار الحالي بدون قفزة.")
    Chips {
        Pick("العظمة", boneOptions(st), bone) { bone = it; st.selBone = it }
        Chip("سوّي IK", enabled = bone != null) { st.op("ik_make", obj("bone" to bone), "انسوت سلسلة IK") }
    }
    chains.forEach { c ->
        val id = c.getLong("id"); val ik = c.getDouble("ik")
        Chips {
            Chip("IK", selected = c.getBoolean("pinned") && ik > 0.5) { st.op("ikfk_set", obj("chain" to id, "frame" to st.frame, "ik" to 1.0), "IK من الإطار ${st.frame}") }
            Chip("FK", selected = !c.getBoolean("pinned") || ik <= 0.5) { st.op("ikfk_set", obj("chain" to id, "frame" to st.frame, "ik" to 0.0), "FK من الإطار ${st.frame}") }
            Chip(if (c.getBoolean("pole")) "احذف هدف القطب" else "هدف قطب", selected = c.getBoolean("pole")) { st.op("ik_pole", obj("chain" to id, "frame" to st.frame, "on" to !c.getBoolean("pole"))) }
            Text(ArNames.ar(c.getString("name")), fontSize = 12.sp, color = Pro.Text)
        }
    }
    if (chains.isNotEmpty()) Note("هدف الـ IK والقطب عظمتين زرقاوين: اسحبهن بالمشهد.")
    Title("تثبيت العظام (مسمار)")
    Note("طرف العظمة يبقى بمكانه من الإطار الحالي مهما تحرك الجسم.")
    Chips {
        Chip("ثبّت العظمة المختارة", enabled = bone != null) { st.op("pin_bone", obj("bone" to bone, "frame" to st.frame), "تثبتت") }
        if (bone in pins) Chip("فك التثبيت") { st.op("unpin_bone", obj("bone" to bone), "انفك") }
    }
    if (pins.isNotEmpty()) Note("المثبتة: " + boneOptions(st).filter { it.first in pins }.joinToString("، ") { it.second })
    Title("تثبيت القدم تلقائياً")
    Chips { Chip("ثبّت القدمين على كل الخط الزمني") {
        st.run {
            val r = st.project.call("lock_feet", obj("from" to 0, "to" to st.project.summary.frames - 1)) as? JSONObject
            st.redraw(); st.message = "تثبيت القدم: ${r ?: "تم"}"
        }
    } }
}

@Composable
private fun ConstraintTab(st: WorkState) {
    var bone by remember { mutableStateOf(st.selBone) }
    var delay by remember { mutableFloatStateOf(3f) }
    val list = remember(st.tick) { st.list("constraint_list").objects() }
    Title("متابعة متأخرة (ذيل، شعر، قماش)")
    Note("اختار أول عظمة بالسلسلة: كل عظمة بعدها تتبعها بتأخير.")
    Chips {
        Pick("العظمة", boneOptions(st), bone) { bone = it; st.selBone = it }
        Chip("سوّي متابعة متأخرة", enabled = bone != null) { st.op("delayed_follow", obj("bone" to bone, "delay" to delay.roundToInt()), "انسوت المتابعة") }
    }
    Amount("التأخير (إطار)", delay, 1f..20f, "${delay.roundToInt()}") { delay = it }
    if (list.isNotEmpty()) Title("تأخير القيود الموجودة")
    list.forEach { c ->
        var d by remember(c.getLong("id"), st.tick) { mutableFloatStateOf(c.getDouble("delay").toFloat()) }
        val kind = mapOf("copy_rot" to "نسخ دوران", "copy_loc" to "نسخ مكان", "look_at" to "ينظر إلى")[c.getString("kind")]
        Amount("${c.getString("bone")} ($kind)", d, 0f..30f, "${d.roundToInt()}", done = { st.op("constraint_delay", obj("id" to c.getLong("id"), "delay" to d.roundToInt())) }) { d = it }
    }
    Title("نوابض جاهزة لسلسلة")
    Chips {
        listOf("hair" to "شعر", "tail" to "ذيل", "cloth" to "قماش", "ear" to "أذن").forEach { (k, t) ->
            Chip(t, enabled = bone != null) { st.op("spring_chain", obj("bone" to bone, "part" to k), "انضافت نوابض $t") }
        }
        Chip("شيل النوابض", enabled = bone != null) { st.op("spring_chain", obj("bone" to bone, "on" to false)) }
    }
    Title("اهتزاز الكاميرا (من الإطار الحالي)")
    Chips { listOf("hand" to "كاميرا بالإيد", "walk" to "مشي", "hit" to "ضربة", "quake" to "زلزال", "off" to "شيل الاهتزاز").forEach { (k, t) -> Chip(t) { st.op("shake_preset", obj("kind" to k, "frame" to st.frame), t) } } }
}

@Composable
private fun StickTab(st: WorkState) {
    var target by remember { mutableStateOf<Long?>(st.layerId) }
    var onBone by remember { mutableStateOf(false) }
    var channel by remember { mutableStateOf("opacity") }
    var min by remember { mutableStateOf("0") }
    var max by remember { mutableStateOf("1") }
    var stick by remember { mutableStateOf<Long?>(null) }
    val sticks = remember(st.tick) { st.list("attr_list").objects() }
    Title("عصا تتحكم بخاصية")
    Chips {
        Chip("طبقة", selected = !onBone) { onBone = false; target = st.layerId; channel = "opacity"; min = "0"; max = "1" }
        Chip("عظمة", selected = onBone) { onBone = true; target = st.selBone; channel = "rot"; min = "-1.5"; max = "1.5" }
        Pick(if (onBone) "العظمة" else "الطبقة", if (onBone) boneOptions(st) else layerOptions(st), target) { target = it }
    }
    Chips {
        (if (onBone) listOf("rot" to "دوران", "x" to "مكان س", "y" to "مكان ص", "sx" to "طول", "sy" to "عرض")
         else listOf("opacity" to "شفافية", "x" to "إزاحة س", "y" to "إزاحة ص", "rot" to "دوران", "z" to "ترتيب", "frame" to "رقم الرسمة"))
            .forEach { (k, t) -> Chip(t, selected = channel == k) { channel = k } }
    }
    Chips {
        OutlinedTextField(min, { min = it }, label = { Text("أقل قيمة", fontSize = 10.sp) }, singleLine = true, modifier = Modifier.width(110.dp))
        OutlinedTextField(max, { max = it }, label = { Text("أعلى قيمة", fontSize = 10.sp) }, singleLine = true, modifier = Modifier.width(110.dp))
        Chip("سوّي العصا", enabled = target != null) {
            val a = obj("channel" to channel, "min" to (min.toDoubleOrNull() ?: 0.0), "max" to (max.toDoubleOrNull() ?: 1.0), "name" to "تحكم")
            a.put(if (onBone) "bone" else "layer", target)
            st.op("attr_bind", a, "انسوت العصا وتطلع بالمشهد")
        }
    }
    Title("عصا متعددة النقاط")
    Note("اضبط الوضعية بالإطار الحالي، اختار مكان المقبض، وسجّل. العصا تمزج بين النقاط.")
    Chips { Pick("العصا", sticks.map { it.getLong("id") to it.getString("name") }, stick) { stick = it } }
    val cur = sticks.firstOrNull { it.getLong("id") == stick }
    if (cur != null) {
        Chips {
            listOf("يسار" to (-1f to 0f), "يمين" to (1f to 0f), "فوك" to (0f to -1f), "جوه" to (0f to 1f), "الوسط" to (0f to 0f)).forEach { (t, p) ->
                Chip("سجّل: $t") { st.op("record_action", obj("id" to stick, "frame" to st.frame, "at" to JSONArray(listOf(p.first, p.second))), "تسجلت نقطة $t") }
            }
        }
        val points = cur.getJSONArray("points")
        (0 until points.length()).forEach { i ->
            val p = points.getJSONArray(i)
            Chips { Chip("احذف") { st.op("stick_point_remove", obj("id" to stick, "index" to i)) }; Note("نقطة ${i + 1}: (${"%.1f".format(p.getDouble(0))} , ${"%.1f".format(p.getDouble(1))})") }
        }
    }
    Title("تبديل الرسومات بعصا أو بزاوية عظمة")
    val switches = remember(st.tick) { st.list("switch_list").objects() }
    if (switches.isEmpty()) Note("ماكو طبقات تبديل بالمشروع.")
    var source by remember { mutableStateOf(st.selBone) }
    switches.forEach { s ->
        val id = s.getLong("id"); val drive = s.optJSONObject("drive")
        Chips {
            Text(s.getString("name"), fontSize = 12.sp, color = Pro.Text)
            Pick("بعصا", sticks.map { it.getLong("id") to it.getString("name") }, drive?.takeIf { it.getString("kind") == "stick" }?.getLong("source")) { st.op("switch_drive", obj("switch" to id, "kind" to "stick", "source" to it)) }
            Pick("بزاوية", boneOptions(st), drive?.takeIf { it.getString("kind") == "angle" }?.getLong("source")) { source = it; st.op("switch_drive", obj("switch" to id, "kind" to "angle", "source" to it)) }
            if (drive != null) Chip("إلغاء") { st.op("switch_drive", obj("switch" to id, "kind" to "")) }
        }
        if (drive?.getString("kind") == "angle") {
            Note("دوّر العظمة للزاوية الي تريدها، واضغط اسم الرسمة حتى تنربط بيها.")
            val options = s.getJSONArray("options")
            Chips { (0 until options.length()).forEach { i -> Chip(options.getString(i)) { st.op("switch_angle_key", obj("switch" to id, "option" to i, "frame" to st.frame), "انربطت ${options.getString(i)} بهالزاوية") } } }
        }
    }
}

@Composable
private fun LayersTab(st: WorkState) {
    val strips = remember(st.tick) { st.list("strips").objects().sortedByDescending { it.optInt("lane") } }
    val active = remember(st.tick) { runCatching { st.project.query("anim_layer_active", JSONObject()) as? Number }.getOrNull()?.toLong() }
    Title("طبقات وشرائط الحركة (NLA)")
    Note("فعّل «سجّل بيها» وحرّك العظام: التعديل ينحفظ بالطبقة فوق الحركة الأساسية، وتكدر تطفيها أو تخففها.")
    Chips {
        Chip("طبقة حركة جديدة") { st.op("anim_layer_add", obj("name" to "طبقة ${strips.size + 1}"), "انضافت وتفعّلت") }
        Chip("انقل مفاتيح العظمة المختارة لطبقة", enabled = st.selBone != null) { st.op("keys_to_layer", obj("bones" to JSONArray(listOf(st.selBone))), "انتقلت") }
        Chip("انقل كل المفاتيح لطبقة") { st.op("keys_to_layer", obj(), "انتقلت") }
        Chip("وقّف التسجيل بالطبقة", enabled = active != null) { st.op("anim_layer_activate", obj(), "التسجيل رجع للأساس") }
    }
    strips.forEach { s ->
        val id = s.getLong("id"); val muted = s.optBoolean("muted"); val lane = s.optInt("lane")
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(5.dp)).background(Pro.Bar).border(1.dp, if (active == id) Pro.Accent else Pro.Line, RoundedCornerShape(5.dp)).padding(6.dp)) {
            fun set(k: String, v: Any) = st.op("update_strip", obj("id" to id, k to v))
            Chips {
                Chip("حذف") { st.op("remove_strip", obj("id" to id)) }
                Chip(if (muted) "مطفي" else "شغال", selected = !muted) { set("muted", !muted) }
                Chip("إضافي", selected = s.optBoolean("additive")) { set("additive", !s.optBoolean("additive")) }
                if (s.optBoolean("layer")) Chip("سجّل بيها", selected = active == id) { st.op("anim_layer_activate", obj("id" to id)) }
                Chip("فوق") { set("lane", lane + 1) }
                Chip("جوه") { set("lane", (lane - 1).coerceAtLeast(0)) }
                Text("${s.getString("name")} (مسار $lane)", fontSize = 12.sp, color = Pro.Text)
            }
            var inf by remember(id, st.tick) { mutableFloatStateOf(s.optDouble("influence", 1.0).toFloat()) }
            Amount("التأثير", inf, 0f..1f, done = { set("influence", inf) }) { inf = it }
            if (!s.optBoolean("layer")) {
                var fin by remember(id, st.tick) { mutableFloatStateOf(s.optDouble("fade_in", 0.0).toFloat()) }
                var fout by remember(id, st.tick) { mutableFloatStateOf(s.optDouble("fade_out", 0.0).toFloat()) }
                var from by remember(id, st.tick) { mutableFloatStateOf(s.optDouble("start", 0.0).toFloat()) }
                Amount("دخول تدريجي", fin, 0f..48f, "${fin.roundToInt()}", done = { set("fade_in", fin.roundToInt()) }) { fin = it }
                Amount("خروج تدريجي", fout, 0f..48f, "${fout.roundToInt()}", done = { set("fade_out", fout.roundToInt()) }) { fout = it }
                Amount("البداية", from, 0f..(st.project.summary.frames - 1).coerceAtLeast(1).toFloat(), "${from.roundToInt()}", done = { set("start", from.roundToInt()) }) { from = it }
            }
        }
    }
}

private val INTERPS = listOf("linear" to "خطي", "ease" to "ناعم", "ease_in" to "يبدي بهدوء", "ease_out" to "ينتهي بهدوء", "step" to "قفزة", "bounce" to "نطة", "elastic" to "مطاط")
private val CHANNELS = mapOf("x" to "س", "y" to "ص", "rot" to "دوران", "sx" to "طول", "sy" to "عرض", "frame" to "رسمة", "opacity" to "شفافية", "z" to "ترتيب")

@Composable
private fun GraphTab(st: WorkState) {
    val targets = remember(st.tick) { st.list("graph_targets").objects() }
    var index by remember { mutableIntStateOf(0) }
    val t = targets.getOrNull(index)
    val data = remember(st.tick, index, t?.toString()) {
        t?.let { runCatching { st.project.query("graph_get", obj("target" to it.getJSONObject("target"), "channel" to it.getString("channel"))) as JSONObject }.getOrNull() }
    }
    if (t == null || data == null) { Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Note("ماكو مفاتيح بالمشروع بعد. حرّك عظمة بإطارين أول.") }; return }
    val keys = data.getJSONArray("keys").objects()
    val curve = data.getJSONArray("curve").let { a -> FloatArray(a.length()) { a.getDouble(it).toFloat() } }
    val frames = data.getInt("frames").coerceAtLeast(1)
    var sel by remember(index) { mutableStateOf<Int?>(null) }
    var drag by remember(index, st.tick) { mutableStateOf<Pair<Float, Float>?>(null) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    val lo = minOf(curve.minOrNull() ?: 0f, keys.minOfOrNull { it.getDouble("value").toFloat() } ?: 0f)
    val hi = maxOf(curve.maxOrNull() ?: 1f, keys.maxOfOrNull { it.getDouble("value").toFloat() } ?: 1f)
    val pad = ((hi - lo) * 0.15f).coerceAtLeast(0.2f)
    val y0 = lo - pad; val y1 = hi + pad
    fun px(f: Float) = 24f + f / frames * (size.width - 48f)
    fun py(v: Float) = size.height - 16f - (v - y0) / (y1 - y0) * (size.height - 32f)
    fun send(list: List<JSONObject>) = st.op("graph_set", obj("target" to t.getJSONObject("target"), "channel" to t.getString("channel"), "keys" to JSONArray(list)))
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxWidth().padding(4.dp)) {
            Chips { Pick("المسار", targets.mapIndexed { i, o -> i.toLong() to "${ArNames.ar(o.getString("name"))} • ${CHANNELS[o.getString("channel")] ?: o.getString("channel")} (${o.getInt("count")})" }, index.toLong()) { index = it.toInt() } }
        }
        Canvas(Modifier.weight(1f).fillMaxWidth().background(Pro.Stage).onSizeChanged { size = it }.pointerInput(index, st.tick, size) {
            awaitEachGesture {
                val d = awaitFirstDown()
                val hit = keys.indices.minByOrNull { hypot(px(keys[it].getDouble("frame").toFloat()) - d.position.x, py(keys[it].getDouble("value").toFloat()) - d.position.y) }
                    ?.takeIf { hypot(px(keys[it].getDouble("frame").toFloat()) - d.position.x, py(keys[it].getDouble("value").toFloat()) - d.position.y) < 60f }
                sel = hit
                if (hit == null) { st.frame = ((d.position.x - 24f) / (size.width - 48f) * frames).roundToInt().coerceIn(0, frames); return@awaitEachGesture }
                var last = d.position
                while (true) {
                    val e = awaitPointerEvent()
                    val c = e.changes.firstOrNull { it.id == d.id } ?: break
                    if (!c.pressed) break
                    last = c.position; c.consume()
                    drag = ((last.x - 24f) / (size.width - 48f) * frames).roundToInt().coerceIn(0, frames).toFloat() to y0 + (size.height - 16f - last.y) / (size.height - 32f) * (y1 - y0)
                }
                val to = drag
                if (to != null && (last - d.position).getDistance() > 6f) {
                    send(keys.mapIndexed { i, k -> if (i == hit) JSONObject(k.toString()).put("frame", to.first.toDouble()).put("value", to.second.toDouble()) else k }); sel = null
                }
                drag = null
            }
        }) {
            (0..8).forEach { val x = px(it * frames / 8f); drawLine(Pro.Line, Offset(x, 0f), Offset(x, this.size.height), 1f) }
            drawLine(Pro.Dim, Offset(0f, py(0f)), Offset(this.size.width, py(0f)), 1f)
            drawLine(Pro.Accent, Offset(px(st.frame.toFloat()), 0f), Offset(px(st.frame.toFloat()), this.size.height), 2f)
            for (i in 1 until curve.size) drawLine(Color(0xFF16B8C8), Offset(px((i - 1) * frames / 240f), py(curve[i - 1])), Offset(px(i * frames / 240f), py(curve[i])), 3f)
            keys.forEachIndexed { i, k ->
                val p = if (sel == i && drag != null) Offset(px(drag!!.first), py(drag!!.second)) else Offset(px(k.getDouble("frame").toFloat()), py(k.getDouble("value").toFloat()))
                drawCircle(if (sel == i) Pro.Accent else Color.White, 9f, p)
            }
        }
        Column(Modifier.fillMaxWidth().background(Pro.Bar).padding(6.dp)) {
            val s = sel?.takeIf { it in keys.indices }
            if (s == null) Note("اضغط على مفتاح حتى تختاره، واسحبه حتى تغيّر وقته وقيمته.")
            else Chips {
                Chip("احذف المفتاح") { send(keys.filterIndexed { i, _ -> i != s }); sel = null }
                INTERPS.forEach { (k, name) -> Chip(name, selected = keys[s].getJSONObject("interp").getString("kind") == k) { send(keys.mapIndexed { i, o -> if (i == s) JSONObject(o.toString()).put("interp", JSONObject().put("kind", k)) else o }) } }
                Text("إطار ${keys[s].getDouble("frame").roundToInt()}", fontSize = 11.sp, color = Pro.Dim)
            }
        }
    }
}

@Composable
private fun MoreTab(st: WorkState) {
    val end = st.project.summary.frames - 1
    var from by remember { mutableFloatStateOf(0f) }
    var to by remember { mutableFloatStateOf(minOf(24, end).toFloat()) }
    Title("حلقة حركة (Loop)")
    Note("آخر المدى يصير مثل أوله، وبعده الحركة تتكرر.")
    Amount("من إطار", from, 0f..end.coerceAtLeast(1).toFloat(), "${from.roundToInt()}") { from = it }
    Amount("إلى إطار", to, 0f..end.coerceAtLeast(1).toFloat(), "${to.roundToInt()}") { to = it }
    val a = from.roundToInt(); val b = to.roundToInt()
    val only = st.selBone?.let { JSONArray(listOf(it)) } ?: JSONArray()
    Chips {
        Chip("سوّي حلقة") { st.op("loop_make", obj("from" to a, "to" to b), "انسوت الحلقة") }
        Chip("حلقة للعظمة المختارة", enabled = st.selBone != null) { st.op("loop_make", obj("from" to a, "to" to b, "bones" to only), "انسوت الحلقة") }
        Chip("افحص الوصلة") { st.run { val r = st.project.query("loop_check", obj("from" to a, "to" to b)) as JSONObject; st.message = "فرق الوصلة: دوران ${"%.1f".format(r.getDouble("deg"))}°، مكان ${"%.0f".format(r.getDouble("px"))} بكسل" } }
    }
    Title("مط أو تقصير المدى")
    Chips { listOf(0.5f to "أسرع ×٢", 0.75f to "أسرع شوية", 1.5f to "أبطأ شوية", 2f to "أبطأ ×٢").forEach { (k, t) -> Chip(t) { st.op("keys_shift", obj("from" to a, "to" to b, "factor" to k), t) } } }
    Chips {
        Chip("أدخل 6 إطارات فارغة عند «من»") { st.op("keys_shift", obj("from" to a, "to" to end, "delta" to 6)) }
    }
    Title("رقعة المفاصل")
    Chips { Chip("رقع كل مفاصل الطبقة الحالية") { st.run { val n = st.project.call("patch_joints", obj("layer" to st.layerId)); st.redraw(); st.message = "انضافت $n رقعة" } } }
    Title("رجفة الخط الذكية")
    Chips {
        listOf("دائمة ناعمة" to false, "بس وقت الحركة" to true).forEach { (t, moving) ->
            Chip(t) { st.op("set_line_mods", obj("layer" to st.layerId, "mods" to JSONArray(listOf(obj("kind" to "boil", "amount" to 1.6, "every" to 2, "moving" to moving, "smooth" to true)))), "انضافت للطبقة الحالية") }
        }
        Chip("شيلها") { st.op("set_line_mods", obj("layer" to st.layerId, "mods" to JSONArray())) }
    }
    Title("العظام الذكية: قوة التأثير")
    val smart = remember(st.tick) { runCatching { (st.project.query("smart_list", JSONObject()) as JSONObject).getJSONArray("smart").objects() }.getOrDefault(emptyList()) }
    if (smart.isEmpty()) Note("ماكو عظام ذكية بالمشروع.")
    smart.forEach { s ->
        val bone = s.optLong("bone")
        var g by remember(bone, st.tick) { mutableFloatStateOf(st.project.summary.meta["smart_gain:$bone"]?.toFloatOrNull() ?: 1f) }
        Amount(boneOptions(st).firstOrNull { it.first == bone }?.second ?: "عظمة $bone", g, 0f..2f, done = { st.op("smart_gain", obj("bone" to bone, "gain" to g)) }) { g = it }
    }
    Title("العظام البديلة (بدون قفزة)")
    val sets = remember(st.tick) { st.list("bone_sets").objects() }
    if (sets.isEmpty()) Note("ماكو مجموعات عظام بديلة. تنسوى من المختبر.")
    sets.forEach { s ->
        val options = s.getJSONArray("options")
        Chips {
            Text(s.optString("name"), fontSize = 12.sp, color = Pro.Text)
            (0 until options.length()).forEach { i ->
                Chip(options.getJSONObject(i).optString("name")) {
                    st.run {
                        st.project.begin()
                        st.project.call("bone_set_match", obj("set" to s.getLong("id"), "option" to i, "frame" to st.frame))
                        st.project.call("bone_set_key", obj("id" to s.getLong("id"), "frame" to st.frame, "option" to i))
                        st.project.commit(); st.redraw()
                    }
                }
            }
        }
    }
}
