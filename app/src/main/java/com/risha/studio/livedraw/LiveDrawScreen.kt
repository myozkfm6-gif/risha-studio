package com.risha.studio.livedraw

import android.graphics.Bitmap
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.engine.LayerInfo
import com.risha.studio.engine.Project
import com.risha.studio.home.ProjectStore
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Ic
import com.risha.studio.ui.Icon
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

enum class LiveView(val key: String) { Original("original"), Result("result"), Overlay("overlay"), Diff("diff") }
enum class LiveTab(val key: String) { Compare("compare"), Parts("parts"), Joints("joints"), Settings("settings") }

private val KINDS = listOf("head", "hair", "hat", "nose", "mouth", "neck", "torso", "detail", "piece") + listOf("ear", "eyebrow", "eye", "pupil", "eyelid", "arm_upper", "arm_lower", "hand", "leg", "foot").flatMap { listOf("${it}_l", "${it}_r") }
private val LINKS = listOf("hip" to "neck", "neck" to "head") + listOf("l", "r").flatMap { s -> listOf("neck" to "shoulder_$s", "shoulder_$s" to "elbow_$s", "elbow_$s" to "wrist_$s", "wrist_$s" to "hand_$s", "hip" to "thigh_$s", "thigh_$s" to "knee_$s", "knee_$s" to "foot_$s") }

/** رسم حي: صورة ← تحليل ← مراجعة ← مشروع ريشة. */
@Composable
fun LiveDrawScreen(store: ProjectStore, onOpen: (Project) -> Unit, onClose: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    val live = remember { LiveDrawing(ctx.applicationContext) }
    DisposableEffect(Unit) { onDispose { live.dispose() } }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u ->
        if (u != null) live.load(com.risha.studio.home.displayName(ctx, u) ?: "رسم حي") { ctx.contentResolver.openInputStream(u)?.use { it.readBytes() } }
    }
    var ask by remember { mutableStateOf(false) }; var saving by remember { mutableStateOf(false) }
    fun leave() { if (live.project != null || live.busy) ask = true else onClose() }
    com.risha.studio.ui.Dialog({ leave() }, DialogProperties(usePlatformDefaultWidth = false)) {
        LiveDrawPanel(live, saving, { pick.launch("image/*") }, { t ->
            val name = live.source?.name ?: "رسم حي"
            live.hand(t)?.let { p -> saving = true; scope.launch {
                val r = withContext(Dispatchers.IO) { runCatching { store.adopt(p, name) } }; saving = false
                r.onSuccess(onOpen).onFailure { p.close(); live.problem = "e_fail" }
            } }
        }, { leave() }, ask, { ask = false }, onClose)
    }
}

@Composable
fun LiveDrawPanel(live: LiveDrawing, saving: Boolean, onImport: () -> Unit, onSend: (LiveText) -> Unit, onLeave: () -> Unit, ask: Boolean = false, onStay: () -> Unit = {}, onClose: () -> Unit = {}, tab0: LiveTab = LiveTab.Compare, view0: LiveView = LiveView.Result) {
    val ctx = LocalContext.current
    var t by remember { mutableStateOf(LiveText.load(ctx)) }
    var tab by remember { mutableStateOf(tab0) }; var view by remember { mutableStateOf(view0) }; var mix by remember { mutableFloatStateOf(0.5f) }
    var adding by remember { mutableStateOf<String?>(null) }; var held by remember { mutableStateOf<String?>(null) }
    CompositionLocalProvider(LocalLayoutDirection provides if (t.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(Modifier.fillMaxSize().systemBarsPadding().padding(10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(Ic.LiveDraw, Brand.SunnyOrange, 26.dp); Spacer(Modifier.width(8.dp))
                    Text(t["title"], Modifier.weight(1f), fontWeight = FontWeight.ExtraBold, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    var langs by remember { mutableStateOf(false) }
                    Box { TextButton({ langs = true }) { Text(t["language"]) }
                        DropdownMenu(langs, { langs = false }) { LiveText.LANGS.forEach { l -> DropdownMenuItem({ Text(t.nameOf(l), fontWeight = if (l == t.lang) FontWeight.Bold else null) }, { LiveText.save(ctx, l); t = t.with(l); langs = false }) } } }
                    Box(Modifier.size(42.dp).clip(CircleShape).clickable { onLeave() }.semantics { contentDescription = t["close"] }, contentAlignment = Alignment.Center) { Icon(Ic.Close, Brand.DeepPurple, 22.dp) }
                }
                BoxWithConstraints(Modifier.weight(1f)) {
                    val wide = maxWidth > maxHeight
                    val picture: @Composable (Modifier) -> Unit = { m -> Column(m, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        if (live.project != null) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { LiveView.entries.forEach { v -> FilterChip(view == v, { view = v }, { Text(t[v.key], fontSize = 12.sp) }) } }
                        LivePicture(live, t, view, mix, tab == LiveTab.Joints, tab == LiveTab.Parts, adding, held, { held = it }, { adding = null }, Modifier.weight(1f).fillMaxWidth())
                        if (view == LiveView.Overlay && live.project != null) Row(verticalAlignment = Alignment.CenterVertically) { Text(t["original"], fontSize = 11.sp); Slider(mix, { mix = it }, Modifier.weight(1f).padding(horizontal = 8.dp).semantics { contentDescription = t["overlay"] }); Text(t["result"], fontSize = 11.sp) }
                    } }
                    val controls: @Composable (Modifier) -> Unit = { m -> Column(m, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Actions(live, t, saving, onImport, onSend)
                        if (live.project != null) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { LiveTab.entries.forEach { v -> FilterChip(tab == v, { tab = v; adding = null }, { Text(t[v.key], fontSize = 12.sp) }) } }
                        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            when { live.project == null -> { Text(t["intro"], fontSize = 13.sp, color = Brand.Muted); if (live.source != null) Settings(live, t) }
                                tab == LiveTab.Compare -> Scores(live, t); tab == LiveTab.Parts -> Parts(live, t); tab == LiveTab.Joints -> Joints(live, t, adding, { adding = it }, held, { held = it }); else -> Settings(live, t) }
                        }
                    } }
                    if (wide) Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(12.dp)) { picture(Modifier.weight(1.3f).fillMaxHeight()); controls(Modifier.weight(1f).fillMaxHeight()) }
                    else Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) { picture(Modifier.weight(1.1f).fillMaxWidth()); controls(Modifier.weight(1f).fillMaxWidth()) }
                }
            }
        }
        if (ask) AlertDialog(onStay, { TextButton(onClose) { Text(t["close"]) } }, dismissButton = { TextButton(onStay) { Text(t["cancel"]) } }, text = { Text(t["leave"]) })
    }
}

@Composable
private fun Actions(live: LiveDrawing, t: LiveText, saving: Boolean, onImport: () -> Unit, onSend: (LiveText) -> Unit) {
    if (live.busy) {
        Text(if (live.paused) t["paused"] else t["s_" + STAGES[live.stage]], fontSize = 13.sp, fontWeight = FontWeight.Bold)
        LinearProgressIndicator({ (live.stage + live.part) / STAGES.size }, Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { OutlinedButton({ live.pause(!live.paused) }) { Text(t[if (live.paused) "resume" else "pause"]) }; TextButton({ live.cancel() }) { Text(t["cancel"]) } }
        if (live.draftOnly) Text(t["preview"], fontSize = 12.sp, color = Brand.Muted)
    } else {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (live.source == null) Button(onImport) { Text(t["import"]) } else {
                if (live.project == null) Button({ live.analyse() }) { Text(t["start"]) } else Button({ onSend(t) }, enabled = !saving) { Text(t["send"]) }
                if (live.project != null) OutlinedButton({ live.analyse() }, enabled = !saving) { Text(t["redraw"]) }
                if (live.edited) OutlinedButton({ live.undo() }, enabled = !saving) { Text(t["undo"]) }
                OutlinedButton(onImport, enabled = !saving) { Text(t["import"]) }
            }
        }
    }
    live.problem?.let { Text(t[it] + if (it == "e_fail" && live.detail.isNotBlank()) ": ${live.detail}" else "", fontSize = 13.sp, color = if (it == "e_big" || it == "cancelled") Brand.Muted else Brand.RoosterRed) }
}

@Composable
private fun Settings(live: LiveDrawing, t: LiveText) {
    val o = live.opt
    @Composable fun bar(k: String, v: Float, r: ClosedFloatingPointRange<Float>, shown: String, set: (Float) -> Unit) = Column { Row { Text(t[k], Modifier.weight(1f), fontSize = 13.sp); Text(shown, fontSize = 12.sp, color = Brand.Muted) }; Slider(v.coerceIn(r), set, valueRange = r, enabled = !live.busy, modifier = Modifier.height(34.dp).semantics { contentDescription = t[k] }) }
    bar("size", o.size.toFloat(), 600f..2800f, "${o.size}²") { live.opt = o.copy(size = (it / 100).toInt() * 100) }
    bar("color", o.color, 1.5f..12f, "%.1f".format(Locale.US, o.color)) { live.opt = o.copy(color = it) }
    bar("lines", o.lines, 0f..1f, "${(o.lines * 100).toInt()}%") { live.opt = o.copy(lines = it) }
    bar("speck", o.speck, 0f..100f, "${o.speck.toInt()}") { live.opt = o.copy(speck = it) }
    bar("smooth", o.smooth, 0f..1f, "${(o.smooth * 100).toInt()}%") { live.opt = o.copy(smooth = it) }
    Row(verticalAlignment = Alignment.CenterVertically) { Text(t["split"], Modifier.weight(1f), fontSize = 13.sp); Switch(o.split, { live.opt = o.copy(split = it) }, enabled = !live.busy) }
    Text(t["kept"], fontSize = 12.sp, color = Brand.Muted)
    TextButton({ live.opt = LiveOpt() }, enabled = !live.busy && o != LiveOpt()) { Text(t["reset"]) }
}

@Composable
private fun Scores(live: LiveDrawing, t: LiveText) {
    val n = live.report ?: return; val s = n.getJSONObject("score")
    for ((k, f) in listOf("m_color" to "color", "m_edges" to "edges", "m_shape" to "shape")) { val v = s.getDouble(f).toFloat()
        Column { Row { Text(t[k], Modifier.weight(1f), fontSize = 13.sp); Text("%.1f%%".format(Locale.US, v * 100), fontWeight = FontWeight.Bold, fontSize = 13.sp) }; LinearProgressIndicator({ v }, Modifier.fillMaxWidth()) } }
    Text("${t["m_delta"]}: ΔE %.1f".format(Locale.US, s.getDouble("delta")), fontSize = 13.sp)
    Text("${t["layers"]}: ${live.drawn.size}  ·  %.1f ${t["sec"]}".format(Locale.US, n.getJSONArray("ms").let { it.getDouble(it.length() - 1) } / 1000), fontSize = 13.sp)
    Text(t["m_note"], fontSize = 12.sp, color = Brand.Muted)
    val pal = n.optJSONArray("palette")
    if (pal != null) { Text(t["palette"], fontSize = 13.sp, fontWeight = FontWeight.Bold)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (i in 0 until pal.length()) Column(horizontalAlignment = Alignment.CenterHorizontally) { Box(Modifier.size(30.dp).clip(RoundedCornerShape(8.dp)).background(Color(android.graphics.Color.parseColor(pal.getString(i)))).border(1.dp, Brand.Line, RoundedCornerShape(8.dp))); Text(pal.getString(i), fontSize = 8.sp, color = Brand.Muted) } } }
    Text(t["review"], fontSize = 12.sp, color = Brand.Muted)
}

@Composable
private fun Parts(live: LiveDrawing, t: LiveText) {
    Text(t["part_hint"], fontSize = 12.sp, color = Brand.Muted)
    var naming by remember { mutableStateOf<LayerInfo?>(null) }
    // الي لگدام فوگ، مثل قائمة الطبقات
    live.drawn.asReversed().forEach { l ->
        val on = l.id == live.selected
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(if (on) Brand.SoftPeach else Brand.Surface).clickable { live.select(if (on) null else l.id) }.padding(horizontal = 8.dp, vertical = 4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(live.title(l, t), Modifier.weight(1f), fontSize = 13.sp, fontWeight = if (on) FontWeight.Bold else null)
                Box(Modifier.size(36.dp).clip(CircleShape).clickable { live.visible(l) }.semantics { contentDescription = t["show"] }, contentAlignment = Alignment.Center) { Icon(if (l.visible) Ic.Eye else Ic.EyeOff, Brand.Muted, 18.dp) }
            }
            if (on) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                var kinds by remember { mutableStateOf(false) }
                Box { Small(t["type"]) { kinds = true }; DropdownMenu(kinds, { kinds = false }) { KINDS.forEach { k -> DropdownMenuItem({ Text(t.part(k)) }, { kinds = false; live.retype(l.id, k) }) } } }
                Small(t["rename"]) { naming = l }; Small(t["front"]) { live.move(l.id, 1) }; Small(t["back"]) { live.move(l.id, -1) }; Small(t["merge"]) { live.merge(l.id) }; Small(t["delete"]) { live.remove(l.id) }
            }
        }
    }
    naming?.let { l -> var s by remember(l) { mutableStateOf(live.title(l, t)) }
        AlertDialog({ naming = null }, { TextButton({ live.rename(l.id, s); naming = null }, enabled = s.isNotBlank()) { Text(t["rename"]) } }, dismissButton = { TextButton({ naming = null }) { Text(t["cancel"]) } }, text = { OutlinedTextField(s, { s = it.take(60) }, singleLine = true) }) }
}

@Composable private fun Small(s: String, onClick: () -> Unit) = TextButton(onClick, contentPadding = PaddingValues(horizontal = 8.dp)) { Text(s, fontSize = 12.sp) }

@Composable
private fun Joints(live: LiveDrawing, t: LiveText, adding: String?, onAdd: (String?) -> Unit, held: String?, onHold: (String?) -> Unit) {
    Text(t["joint_hint"], fontSize = 12.sp, color = Brand.Muted)
    if (held != null && live.joints.any { it.name == held }) Row(verticalAlignment = Alignment.CenterVertically) { Text(t.joint(held), Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 13.sp); Small(t["joint_remove"]) { live.removeJoint(held); onHold(null) } }
    val lack = JOINTS.filter { n -> live.joints.none { it.name == n } }
    if (lack.isNotEmpty()) { Text(t["joint_add"], fontSize = 12.sp, color = Brand.Muted)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { lack.forEach { n -> FilterChip(adding == n, { onAdd(if (adding == n) null else n) }, { Text(t.joint(n), fontSize = 12.sp) }) } } }
    Button({ live.buildRig() }, Modifier.fillMaxWidth(), enabled = !live.busy) { Icon(Ic.Bone, Color.White, 18.dp); Spacer(Modifier.width(6.dp)); Text(t["rig"]) }
    if (!live.canRig) Text(t["need"], fontSize = 12.sp, color = Brand.RoosterRed)
    live.rig?.let { r -> Text("${t["bones"]}: ${r.getInt("bones")}", fontWeight = FontWeight.Bold, fontSize = 13.sp)
        val m = r.getJSONArray("missing"); if (m.length() > 0) Text("${t["missing"]}: " + (0 until m.length()).joinToString("، ".takeIf { t.rtl } ?: ", ") { t.joint(m.getString(it)) }, fontSize = 12.sp, color = Brand.Muted) }
}

/** الصورة بتكبير وتحريك بإصبعين؛ بصفحة المفاصل الإصبع الواحد يسحب النقطة. */
@Composable
private fun LivePicture(live: LiveDrawing, t: LiveText, view: LiveView, mix: Float, jointsOn: Boolean, partsOn: Boolean, adding: String?, held: String?, onHold: (String?) -> Unit, onAdded: () -> Unit, modifier: Modifier) {
    var zoom by remember(live.source) { mutableFloatStateOf(1f) }; var pan by remember(live.source) { mutableStateOf(Offset.Zero) }
    val base: Bitmap? = if (live.project == null) live.source?.preview else when (view) { LiveView.Original, LiveView.Overlay -> live.original; LiveView.Result -> live.result; LiveView.Diff -> live.difference }
    val img = remember(base) { base?.asImageBitmap() }; val top = remember(live.result) { live.result?.asImageBitmap() }; val focus = remember(live.focus) { live.focus?.asImageBitmap() }
    val p = live.project; val dw = (p?.summary?.width ?: base?.width ?: 1).toFloat(); val dh = (p?.summary?.height ?: base?.height ?: 1).toFloat()
    val nowAdding by rememberUpdatedState(adding); val nowJoints by rememberUpdatedState(jointsOn && p != null)
    fun fit(w: Float, h: Float): Pair<Float, Offset> { val k = minOf(w / dw, h / dh) * 0.96f * zoom; return k to Offset((w - dw * k) / 2 + pan.x, (h - dh * k) / 2 + pan.y) }
    Box(modifier.clip(RoundedCornerShape(14.dp)).background(Brand.Surface).border(1.dp, Brand.Line, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
        if (img == null) { Text(if (live.busy) "…" else t["import"], color = Brand.Muted); return@Box }
        Canvas(Modifier.fillMaxSize().semantics { contentDescription = t[view.key] }.pointerInput(dw, dh) {
            val reach = 34.dp.toPx()
            awaitEachGesture {
                val d = awaitFirstDown(); val (k, o) = fit(size.width.toFloat(), size.height.toFloat()); val at = (d.position - o) / k; var grab: String? = null; var slip = Offset.Zero
                if (nowJoints) { val a = nowAdding
                    if (a != null) { live.moveJoint(a, at.x, at.y); grab = a; onAdded(); onHold(a) } else live.joints.minByOrNull { (Offset(it.x, it.y) - at).getDistance() }?.takeIf { (Offset(it.x, it.y) - at).getDistance() * k < reach }?.let { grab = it.name; slip = Offset(it.x, it.y) - at; onHold(it.name) } }
                do { val e = awaitPointerEvent(); val n = e.changes.count { it.pressed }
                    if (n > 1) { grab = null; val z = e.calculateZoom(); val c = e.calculateCentroid(); val m = e.calculatePan(); val z2 = (zoom * z).coerceIn(1f, 12f); val mid = Offset(size.width / 2f, size.height / 2f)
                        if (c.isSpecified()) { pan = if (z2 == 1f) Offset.Zero else (pan - (c - mid)) * (z2 / zoom) + (c - mid) + m; zoom = z2 }; e.changes.forEach { it.consume() } }
                    else if (n == 1) { val c = e.changes.first { it.pressed }; val g = grab
                        if (c.positionChanged()) { if (g != null) { val (k2, o2) = fit(size.width.toFloat(), size.height.toFloat()); val q = (c.position - o2) / k2 + slip; live.moveJoint(g, q.x, q.y) } else if (zoom > 1f) pan += c.position - c.previousPosition; c.consume() } }
                } while (e.changes.any { it.pressed })
            }
        }) {
            val (k, o) = fit(size.width, size.height); val at = IntOffset(o.x.toInt(), o.y.toInt()); val box = IntSize((dw * k).toInt().coerceAtLeast(1), (dh * k).toInt().coerceAtLeast(1))
            val dim = partsOn && focus != null && p != null
            drawImage(img, dstOffset = at, dstSize = box, alpha = if (dim) 0.18f else 1f)
            if (view == LiveView.Overlay && top != null && p != null && !dim) drawImage(top, dstOffset = at, dstSize = box, alpha = mix)
            if (dim) drawImage(focus!!, dstOffset = at, dstSize = box)
            if (jointsOn && p != null) bones(live.joints, k, o, held)
        }
    }
}
private fun Offset.isSpecified() = this != Offset.Unspecified

private fun DrawScope.bones(joints: List<LiveJoint>, k: Float, o: Offset, held: String?) {
    val at = joints.associate { it.name to Offset(it.x, it.y) * k + o }
    LINKS.forEach { (a, b) -> val p = at[a]; val q = at[b]; if (p != null && q != null) { drawLine(Color.White, p, q, 5.dp.toPx(), StrokeCap.Round); drawLine(Color(0xFFF43D4E), p, q, 2.5.dp.toPx(), StrokeCap.Round) } }
    joints.forEach { j -> val p = at.getValue(j.name); val r = if (j.name == held) 9.dp.toPx() else 6.dp.toPx(); drawCircle(Color.White, r + 2.dp.toPx(), p); drawCircle(if (j.sure) Color(0xFF5B2A86) else Color(0xFFFF8A1E), r, p) }
}
