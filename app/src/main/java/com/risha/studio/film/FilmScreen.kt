package com.risha.studio.film

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.spring
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.*
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import com.risha.studio.home.ProjectStore
import com.risha.studio.home.shareFile
import com.risha.studio.ui.*
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Dialog
import com.risha.studio.ui.Icon
import com.risha.studio.ui.Text
import kotlinx.coroutines.*
import kotlin.math.*

private val Night = Color(0xFF0E1318); private val Deck = Color(0xFF161D25); private val Deck2 = Color(0xFF212B36); private val Txt = Color(0xFFE8ECEF); private val Dim = Color(0xFF8E9BA8)
private fun tone(c: Clip) = when (c.kind) { "scene" -> Color(0xFFDC3A30); "video" -> Color(0xFF2B7FC4); "image" -> Color(0xFF2F8F6B); "title" -> Color(0xFFC77D0A); "audio" -> Color(0xFF7A4CC2); else -> Color(0xFF5E6B78) }
private val sizes = listOf(Triple("يوتيوب", 1920, 1080), Triple("ريلز وتيك توك", 1080, 1920), Triple("مربع", 1080, 1080), Triple("انستغرام", 1080, 1350))
val filmTransitions = listOf("cut" to "بدون", "dissolve" to "ذوبان", "fade" to "تعتيم", "feather" to "ريشة", "wipe" to "مسح", "slide" to "انزلاق", "push" to "دفع", "zoom" to "تكبير", "spin" to "دوران", "iris" to "دائرة")

/** قائمة الأفلام + فيلم جديد. */
@Composable
fun FilmsTab(store: ProjectStore) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    var v by remember { mutableIntStateOf(0) }; val list by produceState<List<Films.Entry>?>(null, v) { value = withContext(Dispatchers.IO) { Films.list(ctx) } }
    var open by remember { mutableStateOf<java.io.File?>(null) }; var ask by remember { mutableStateOf<Films.Entry?>(null) }
    fun new(w: Int, h: Int) { scope.launch { open = withContext(Dispatchers.IO) { Films.create(ctx, Film("فيلم ${(list?.size ?: 0) + 1}", w, h)) } } }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text("محرّر الفيديو", style = MaterialTheme.typography.headlineLarge, color = Brand.DeepPurple)
        Text("مسارات، قص، انتقالات، ألوان وصوت. وشخصياتك تدخل بخلفية أو بدونها.", color = Brand.Muted, fontSize = 14.sp)
        Column(Modifier.padding(top = 14.dp).fillMaxWidth().clip(feather(28)).background(Brand.Ink).padding(18.dp)) {
            Text("فيلم جديد", style = MaterialTheme.typography.headlineMedium, color = Color.White)
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) { sizes.forEach { (l, w, h) ->
                Column(Modifier.weight(1f).press { new(w, h) }.clip(feather(16)).background(Color(0x2EFFFFFF)).padding(vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(44.dp), contentAlignment = Alignment.Center) { val k = 38f / max(w, h); Box(Modifier.size((w * k).dp, (h * k).dp).clip(RoundedCornerShape(5.dp)).border(2.dp, Brand.Yolk, RoundedCornerShape(5.dp))) }
                    Text(l, color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1) } } }
        }
        if (!list.isNullOrEmpty()) Text("أفلامي", style = MaterialTheme.typography.titleLarge, color = Brand.DeepPurple, modifier = Modifier.padding(top = 18.dp, bottom = 8.dp))
        list?.forEach { e -> Row(Modifier.fillMaxWidth().padding(bottom = 8.dp).press { open = e.file }.clip(feather(18)).background(Brand.Surface).border(1.dp, Brand.Line, feather(18)).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Film, Brand.SunnyOrange, 26.dp); Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(e.film.name, fontWeight = FontWeight.Bold, color = Brand.Charcoal, maxLines = 1, overflow = TextOverflow.Ellipsis); Text("${clock(e.film.len, e.film.fps)} · ${e.film.clips.size} مقطع · ${e.film.w}×${e.film.h}", fontSize = 12.sp, color = Brand.Muted) }
            ToolButton(Ic.Trash, "حذف الفيلم", tint = Brand.Muted) { ask = e } } }
    }
    open?.let { f -> Dialog({ }, androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false, dismissOnBackPress = false, dismissOnClickOutside = false)) { key(f) { FilmScreen(f, store) { open = null; v++ } } } }
    ask?.let { e -> AlertDialog(onDismissRequest = { ask = null }, title = { Text("حذف «${e.film.name}»؟") }, text = { Text("ينحذف ترتيب الفيلم بس. مشاريعك وفيديوهاتك تبقى.") }, confirmButton = { TextButton({ e.file.delete(); ask = null; v++ }) { Text("حذف", color = Brand.RoosterRed) } }, dismissButton = { TextButton({ ask = null }) { Text("إلغاء") } }) }
}

private fun clock(f: Int, fps: Int) = "%d:%02d.%02d".format(java.util.Locale.US, f / fps / 60, f / fps % 60, f % fps)

@Composable
fun FilmScreen(file: java.io.File, store: ProjectStore, onClose: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope(); val st = remember { FilmState(ctx, file, scope) }
    var panel by remember { mutableStateOf<String?>(null) }; var pick by remember { mutableStateOf(false) }; var export by remember { mutableStateOf(false) }
    DisposableEffect(Unit) { st.paint(); onDispose { st.close() } }
    BackHandler { if (panel != null) panel = null else if (st.sel != null) st.sel = null else onClose() }
    LaunchedEffect(st.sel) { if (st.sel == null) panel = null }
    val image = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u -> if (u != null) scope.launch { st.addMedia(u, "image") } }
    val sound = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u -> if (u != null) scope.launch { st.addMedia(u, "audio") } }
    val video = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { u: Uri? -> if (u != null) scope.launch { st.addMedia(u, "video") } }
    CompositionLocalProvider(LocalContentColor provides Txt) { BoxWithConstraints(Modifier.fillMaxSize().background(Night).systemBarsPadding()) {
        val wide = maxWidth > maxHeight
        val stage: @Composable (Modifier) -> Unit = { m -> Column(m) { Bar(st, onClose) { export = true }; Stage(st, Modifier.weight(1f).fillMaxWidth()); Transport(st) } }
        val desk: @Composable (Modifier) -> Unit = { m -> Column(m) {
            Timeline(st, Modifier.weight(1f).fillMaxWidth())
            AnimatedVisibility(panel != null && st.clip != null, enter = expandVertically(spring(0.9f, 500f)) + fadeIn(), exit = shrinkVertically() + fadeOut()) { st.clip?.let { Box(Modifier.fillMaxWidth().heightIn(max = 230.dp).background(Deck)) { Panel(st, it, panel ?: "") } } }
            Tools(st, panel, { panel = if (panel == it) null else it }, { pick = true }, { image.launch("image/*") }, { video.launch(arrayOf("video/*")) }, { sound.launch("audio/*") })
        } }
        if (wide) Row(Modifier.fillMaxSize()) { stage(Modifier.weight(0.44f).fillMaxHeight()); desk(Modifier.weight(0.56f).fillMaxHeight()) }
        else Column(Modifier.fillMaxSize()) { stage(Modifier.weight(0.5f).fillMaxWidth()); desk(Modifier.weight(0.5f).fillMaxWidth()) }
        st.note?.let { n -> LaunchedEffect(n) { delay(3200); st.note = null }; Text(n, color = Color.White, fontSize = 13.sp, modifier = Modifier.align(Alignment.TopCenter).padding(top = 56.dp).clip(feather(14)).background(Color(0xF0A3202B)).padding(horizontal = 16.dp, vertical = 10.dp)) }
    } }
    if (pick) ScenePicker(store, { pick = false }) { n, p, clear -> pick = false; scope.launch { st.addScene(n, p, clear) } }
    if (export) ExportSheet(st) { export = false }
}

@Composable
private fun Bar(st: FilmState, onClose: () -> Unit, onExport: () -> Unit) = Row(Modifier.fillMaxWidth().height(50.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
    var size by remember { mutableStateOf(false) }; var name by remember { mutableStateOf(false) }
    ToolButton(Ic.Back, "رجوع", tint = Txt, onClick = onClose)
    Text(st.film.name, fontWeight = FontWeight.Bold, fontSize = 15.sp, color = Txt, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).clickable { name = true })
    ToolButton(Ic.Undo, "تراجع", tint = if (st.undo.isEmpty()) Dim else Txt) { st.back() }; ToolButton(Ic.Redo, "إعادة", tint = if (st.redo.isEmpty()) Dim else Txt) { st.forward() }
    Box { ToolButton(Ic.Rect, "مقاس الفيلم", tint = Txt) { size = true }
        DropdownMenu(size, { size = false }) { sizes.forEach { (l, w, h) -> DropdownMenuItem({ Text("$l ${w}×$h") }, { size = false; st.change(st.film.copy(w = w, h = h)) }) }; listOf(12, 24, 25, 30, 60).forEach { f -> DropdownMenuItem({ Text("$f إطار بالثانية" + if (st.film.fps == f) " ✓" else "") }, { size = false; retime(st, f) }) } } }
    Box(Modifier.press(onClick = onExport).clip(feather(14)).background(Brand.SunnyOrange).padding(horizontal = 16.dp, vertical = 8.dp)) { Text("تصدير", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 14.sp) }
    if (name) { var t by remember { mutableStateOf(st.film.name) }; AlertDialog(properties = WritingDialog, onDismissRequest = { name = false }, title = { Text("اسم الفيلم") }, text = { OutlinedTextField(t, { t = it.take(40) }, singleLine = true) }, confirmButton = { TextButton({ st.change(st.film.copy(name = t.ifBlank { "فيلمي" })); name = false }) { Text("تم") } }) }
}
/** تغيير سرعة الإطارات: الأوقات تبقى نفسها بالثواني. */
private fun retime(st: FilmState, fps: Int) { val f = st.film; val k = fps / f.fps.toFloat(); fun q(i: Int) = (i * k).roundToInt()
    st.change(f.copy(fps = fps, tracks = f.tracks.map { t -> var end = 0; t.copy(clips = t.clips.map { c -> val s = max(end, q(c.start)); val e = max(s + 1, q(c.end)); end = e; var r = c.copy(start = s, len = e - s, transLen = max(1, q(c.transLen)), fadeIn = q(c.fadeIn), fadeOut = q(c.fadeOut)); for (n in Clip.CHANS) r = r.with(n, r.chan(n).let { ch -> ch.copy(keys = ch.keys.map { it.copy(f = q(it.f)) }.distinctBy { it.f }) }); r }) }))
    st.seek(st.head * k) }

/** المسرح: إصبع يحرك المقطع المختار، وإصبعين يكبرون ويدورون. */
@Composable
private fun Stage(st: FilmState, modifier: Modifier) = Box(modifier.padding(horizontal = 8.dp).clipToBounds(), contentAlignment = Alignment.Center) {
    val f = st.film; val hap = LocalHapticFeedback.current
    Canvas(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { p ->
        // لمسة تختار أعلى مقطع بمكان الإصبع؛ لمسة ثانية بمكان فارغ تلغي الاختيار
        val k = min(size.width / st.film.w.toFloat(), size.height / st.film.h.toFloat()); val nx = (p.x - size.width / 2f) / (st.film.w * k); val ny = (p.y - size.height / 2f) / (st.film.h * k)
        val hit = st.film.tracks.filter { !it.audio && !it.off }.asReversed().mapNotNull { it.at(st.now) }.firstOrNull { c -> val j = st.head - c.start; val z = c.scale.at(j); val hw = if (c.kind == "title") 0.45f else 0.5f; val hh = if (c.kind == "title") c.style.size * 0.9f else 0.5f; abs(nx - c.x.at(j)) < hw * z && abs(ny - c.y.at(j)) < hh * z }
        st.sel = if (hit?.id == st.sel) null else hit?.id } }
        .pointerInput(Unit) { awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false); var ch = Offset.Zero; var go = false; var zoom = 1f; var turn = 0f
            while (true) { val e = awaitPointerEvent(); if (e.changes.none { it.pressed }) break
                val pan = e.calculatePan(); val z = e.calculateZoom(); val r = e.calculateRotation(); ch += pan; zoom *= z; turn += r
                val c = st.clip; if (c == null || !c.visual) continue
                if (!go && (ch.getDistance() > viewConfiguration.touchSlop || abs(zoom - 1) > 0.04f || abs(turn) > 3)) { go = true; st.stop(); st.grab() }
                if (go) { e.changes.forEach { it.consume() }; val k = min(size.width / st.film.w.toFloat(), size.height / st.film.h.toFloat()); val j = st.now - c.start; if (j !in 0..c.len) continue
                    st.edit { q -> val jf = j.toFloat(); var nx = q.x.at(jf) + pan.x / (st.film.w * k); var ny = q.y.at(jf) + pan.y / (st.film.h * k); val nz = (q.scale.at(jf) * z).coerceIn(0.05f, 12f)
                        q.copy(x = q.x.set(j, nx), y = q.y.set(j, ny), scale = if (z == 1f) q.scale else q.scale.set(j, nz), rot = if (r == 0f) q.rot else q.rot.set(j, q.rot.at(jf) + r)) } }
            }
            if (go) { // يلزگ بالنص من يقرب منه
                val c = st.clip; if (c != null) { val j = st.now - c.start; val jf = j.toFloat(); val nx = if (abs(c.x.at(jf)) < 0.012f) 0f else c.x.at(jf); val ny = if (abs(c.y.at(jf)) < 0.012f) 0f else c.y.at(jf); val r = c.rot.at(jf); val q = (r / 90).roundToInt() * 90f; if (nx != c.x.at(jf) || ny != c.y.at(jf) || abs(r - q) < 3) { st.edit { it.copy(x = it.x.set(j, nx), y = it.y.set(j, ny), rot = if (abs(r - q) < 3) it.rot.set(j, q) else it.rot) }; hap.performHapticFeedback(HapticFeedbackType.TextHandleMove) } }
                st.drop() }
        } }.semantics { contentDescription = com.risha.studio.ui.tr("معاينة الفيلم") }) {
        val k = min(size.width / f.w, size.height / f.h); val w = f.w * k; val h = f.h * k; val o = Offset((size.width - w) / 2, (size.height - h) / 2)
        st.image?.let { drawImage(it.asImageBitmap(), dstOffset = IntOffset(o.x.roundToInt(), o.y.roundToInt()), dstSize = IntSize(w.roundToInt(), h.roundToInt()), filterQuality = FilterQuality.Medium) } ?: drawRect(Color.Black, o, Size(w, h))
        val c = st.clip; if (c != null && c.visual && !st.playing && st.now >= c.start && st.now <= c.end) { val j = st.head - c.start
            withTransform({ translate(o.x + w / 2 + c.x.at(j) * w, o.y + h / 2 + c.y.at(j) * h); rotate(c.rot.at(j), Offset.Zero) }) { val z = c.scale.at(j); val hh = if (c.kind == "title") h * c.style.size * 0.8f else h / 2
                drawRect(Brand.Yolk, Offset(-w / 2 * z, -hh * z), Size(w * z, hh * 2 * z), style = Stroke(1.5.dp.toPx())); for (sx in listOf(-1, 1)) for (sy in listOf(-1, 1)) drawCircle(Brand.Yolk, 4.dp.toPx(), Offset(w / 2 * z * sx, hh * z * sy)) } }
    }
    if (f.len == 0) Text("ضيف أول مقطع من الأزرار تحت", color = Dim, fontSize = 14.sp)
}

@Composable
private fun Transport(st: FilmState) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) { Row(Modifier.fillMaxWidth().height(46.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
    Text(clock(st.now, st.film.fps), color = Txt, fontSize = 12.sp, fontWeight = FontWeight.Bold, modifier = Modifier.width(74.dp)); Spacer(Modifier.weight(1f))
    ToolButton(Ic.FlipStart, "لأول قص", tint = Txt) { st.stop(); st.seek((cuts(st).lastOrNull { it < st.now } ?: 0).toFloat()) }
    Box(Modifier.size(44.dp).press { st.toggle() }.semantics { contentDescription = com.risha.studio.ui.tr("تشغيل وإيقاف") }.clip(feather(16)).background(Brand.SunnyOrange), contentAlignment = Alignment.Center) { Icon(if (st.playing) Ic.Pause else Ic.Play, Color.White, 20.dp) }
    ToolButton(Ic.FlipEnd, "للقص الجاي", tint = Txt) { st.stop(); st.seek((cuts(st).firstOrNull { it > st.now } ?: st.film.len).toFloat()) }
    Spacer(Modifier.weight(1f)); Text(clock(st.film.len, st.film.fps), color = Dim, fontSize = 12.sp, textAlign = androidx.compose.ui.text.style.TextAlign.End, modifier = Modifier.width(74.dp))
} }
private fun cuts(st: FilmState) = st.film.clips.flatMap { c -> listOf(c.start, c.end) + if (c.id == st.sel) c.keyFrames().map { it + c.start } else emptyList() }.distinct().sorted()

/** الخط الزمني: المؤشر ثابت بالنص والمسارات تمشي تحته. سحب = تنقل، إصبعين = تكبير، حافة المقطع = قص، ضغطة طويلة = نقل. */
@Composable
private fun Timeline(st: FilmState, modifier: Modifier) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    val d = LocalDensity.current; val hap = LocalHapticFeedback.current; val tm = rememberTextMeasurer(64); val scope = rememberCoroutineScope()
    var ppf by remember { mutableFloatStateOf(with(d) { 3.2.dp.toPx() }) }; var sy by remember { mutableFloatStateOf(0f) }; val fling = remember { androidx.compose.animation.core.Animatable(0f) }
    val th = with(d) { 46.dp.toPx() }; val gap = with(d) { 5.dp.toPx() }; val ruler = with(d) { 24.dp.toPx() }; val side = with(d) { 40.dp.toPx() }
    val rows = st.film.tracks.filter { !it.audio }.asReversed() + st.film.tracks.filter { it.audio }
    val rowsNow by rememberUpdatedState(rows)
    LaunchedEffect(st.film) { st.film.clips.forEach { st.look(it) } }
    fun rowAt(y: Float) = ((y - ruler + sy) / (th + gap)).let { if (it < 0) null else rowsNow.getOrNull(it.toInt()) }
    Box(modifier.background(Deck).clipToBounds()) {
        Canvas(Modifier.fillMaxSize().semantics { contentDescription = com.risha.studio.ui.tr("الخط الزمني") }.pointerInput(Unit) { awaitEachGesture {
            val dn = awaitFirstDown(); scope.launch { fling.stop() }; val mid = size.width / 2f
            fun frame(x: Float) = st.head + (x - mid) / ppf
            if (dn.position.x < side && dn.position.y > ruler) { // عمود المسار: عين/صوت
                val t = rowAt(dn.position.y); val up = waitForUpOrCancellation(); if (up != null && t != null) { up.consume(); st.change(st.film.track(t.id) { it.copy(off = !it.off) }) }; return@awaitEachGesture }
            val row = rowAt(dn.position.y); val f0 = frame(dn.position.x); val grip = 16.dp.toPx() / ppf; val cur = st.clip
            val edge = if (cur != null && row != null && !row.lock && row.clips.any { it.id == cur.id }) { val a = abs(f0 - cur.start); val b = abs(f0 - cur.end); if (min(a, b) > grip) null else a < b } else null
            var mode = if (edge != null) "trim" else ""; var pos = dn.position; var total = Offset.Zero; val vt = androidx.compose.ui.input.pointer.util.VelocityTracker(); val hold0 = row?.at(f0.toInt()); var grab = 0f
            if (mode == "trim") { st.stop(); st.grab() }
            val long = viewConfiguration.longPressTimeoutMillis
            while (true) {
                val e = if (mode.isEmpty()) withTimeoutOrNull(max(1L, long - (currentEvent.changes.first().uptimeMillis - dn.uptimeMillis))) { awaitPointerEvent() } else awaitPointerEvent()
                if (e == null) { if (hold0 != null && row != null && !row.lock) { mode = "move"; st.stop(); st.sel = hold0.id; st.grab(); grab = f0 - hold0.start; hap.performHapticFeedback(HapticFeedbackType.LongPress) } else mode = "scrub"; continue }
                val on = e.changes.filter { it.pressed }; if (on.isEmpty()) break
                if (on.size > 1) { if (mode == "move" || mode == "trim") { e.changes.forEach { it.consume() }; continue }; mode = "zoom"; ppf = (ppf * e.calculateZoom()).coerceIn(0.25.dp.toPx(), 26.dp.toPx()); e.changes.forEach { it.consume() }; continue }
                val c = on.first(); val dx = c.position - pos; pos = c.position; total += dx; vt.addPosition(c.uptimeMillis, c.position)
                if (mode.isEmpty() && total.getDistance() > viewConfiguration.touchSlop) { mode = if (abs(total.y) > abs(total.x) * 1.4f) "scroll" else { st.stop(); "scrub" } }
                when (mode) {
                    "scrub" -> st.seek(st.head - dx.x / ppf)
                    "scroll" -> sy = (sy - dx.y).coerceIn(0f, max(0f, rowsNow.size * (th + gap) + ruler + gap - size.height))
                    "trim" -> { val id = cur!!.id; val base = st.held()!!; var x = frame(c.position.x); listOf(st.head).plus(base.clips.filter { it.id != id }.flatMap { listOf(it.start.toFloat(), it.end.toFloat()) }).minByOrNull { abs(it - x) }?.let { if (abs(it - x) * ppf < 9.dp.toPx()) x = it }
                        st.change(base.trim(id, edge!!, x.roundToInt())) }
                    "move" -> { val id = hold0!!.id; val base = st.held()!!; val t = rowAt(c.position.y)?.id ?: row!!.id; st.change(base.move(id, (frame(c.position.x) - grab).roundToInt(), t, (9.dp.toPx() / ppf).toInt(), st.now))
                        val z = 34.dp.toPx(); if (c.position.x > size.width - z) st.seek(st.head + 1.5f) else if (c.position.x < side + z && st.head > 0) st.seek(st.head - 1.5f) }
                }
                if (mode.isNotEmpty()) c.consume()
            }
            when (mode) {
                "" -> { val h = hold0?.id; st.sel = if (h == st.sel) null else h; if (h == null && dn.position.y < ruler) st.seek(f0) }
                "trim", "move" -> st.drop()
                "scrub" -> { val v = -vt.calculateVelocity().x / ppf; if (abs(v) > 20) scope.launch { fling.snapTo(st.head); fling.animateDecay(v, androidx.compose.animation.core.exponentialDecay(1.6f)) { st.seek(value) } } }
            }
        } }) {
            val mid = size.width / 2; val head = st.head; val fps = st.film.fps
            fun x(f: Float) = mid + (f - head) * ppf
            // المسطرة: المسافة بين الأرقام تتغير ويا التكبير
            val steps = intArrayOf(1, 2, 5, 10, fps, fps * 2, fps * 5, fps * 10, fps * 30, fps * 60, fps * 300); val step = steps.firstOrNull { it * ppf > 54.dp.toPx() } ?: (fps * 600)
            var t = max(0, ((head - mid / ppf) / step).toInt() * step); while (x(t.toFloat()) < size.width) { val px = x(t.toFloat()); drawLine(Color(0x33FFFFFF), Offset(px, ruler * 0.62f), Offset(px, ruler), 1f)
                val s = t / fps; drawText(tm.measure(if (step < fps) "$t" else "%d:%02d".format(java.util.Locale.US, s / 60, s % 60), TextStyle(color = Dim, fontSize = 9.sp)), topLeft = Offset(px + 3.dp.toPx(), 3.dp.toPx())); t += step }
            clipRect(top = ruler) { rows.forEachIndexed { i, tr -> val y = ruler + i * (th + gap) - sy; if (y > size.height || y + th < ruler) return@forEachIndexed
                drawRect(if (tr.audio) Color(0xFF141A22) else Color(0xFF1B232D), Offset(0f, y), Size(size.width, th))
                for (c in tr.clips) { val x0 = x(c.start.toFloat()); val x1 = x(c.end.toFloat()); if (x1 < 0 || x0 > size.width) continue; val w = max(2f, x1 - x0 - 1.5f); val a = if (tr.off) 0.35f else 1f; val col = tone(c); val r = CornerRadius(7.dp.toPx())
                    val body = Path().apply { addRoundRect(androidx.compose.ui.geometry.RoundRect(x0, y, x0 + w, y + th, r)) }
                    clipPath(body) { drawRect(col, Offset(x0, y), Size(w, th), alpha = a * 0.9f)
                        st.strip(c)?.let { b -> val bh = th - 15.dp.toPx(); val bw = bh * b.width / b.height; var q = x0; val im = b.asImageBitmap(); val n0 = max(0, ((-x0) / bw).toInt()); q += n0 * bw; while (q < min(x1, size.width)) { drawImage(im, dstOffset = IntOffset(q.toInt(), (y + 15.dp.toPx()).toInt()), dstSize = IntSize(bw.toInt() + 1, bh.toInt()), alpha = a); q += bw } }
                        if (c.kind == "audio") st.waves[c.path]?.let { e -> val my = y + th * 0.62f; val hh = th * 0.34f; var q = max(x0, 0f); val st0 = 3.dp.toPx(); while (q < min(x1, size.width)) { val s = c.source(c.start + (q - x0) / ppf, fps); val v = e.getOrElse((s * 24).toInt()) { 0f }; drawLine(Color.White, Offset(q, my - v * hh), Offset(q, my + v * hh + 1), 2.dp.toPx() * 0.8f, alpha = 0.75f * a); q += st0 } }
                        if (c.trans != "cut") { val tw = min(w, c.transLen * ppf); drawPath(Path().apply { moveTo(x0, y); lineTo(x0 + tw, y); lineTo(x0, y + th); close() }, Color(0x99FFFFFF)) }
                        if (w > 26.dp.toPx()) { val lx = max(x0, side) + 6.dp.toPx(); val room = (x1 - lx - 4.dp.toPx()).toInt(); if (room > 20) drawText(tm.measure((if (c.speed != 1f && c.speed > 0f) "×${"%.1f".format(java.util.Locale.US, c.speed)} " else "") + c.name.ifBlank { com.risha.studio.ui.tr("لون") }, TextStyle(color = Color.White, fontSize = 9.sp, fontWeight = FontWeight.Bold, fontFamily = Cairo), overflow = TextOverflow.Ellipsis, maxLines = 1, constraints = Constraints(maxWidth = room)), topLeft = Offset(lx, y)) } }
                    if (c.id == st.sel) { drawPath(body, Brand.Yolk, style = Stroke(2.5.dp.toPx())); val g = 9.dp.toPx(); for (e in listOf(x0, x0 + w - g)) { drawRoundRect(Brand.Yolk, Offset(e, y), Size(g, th), CornerRadius(4.dp.toPx())); drawLine(Color(0xFF1B2430), Offset(e + g / 2, y + th * 0.35f), Offset(e + g / 2, y + th * 0.65f), 2.dp.toPx()) }
                        for (k in c.keyFrames()) { val kx = x(c.start + k.toFloat()); val ky = y + th - 7.dp.toPx(); val q = 5.dp.toPx(); drawPath(Path().apply { moveTo(kx, ky - q); lineTo(kx + q, ky); lineTo(kx, ky + q); lineTo(kx - q, ky); close() }, if (abs(k + c.start - st.now) < 1) Color.White else Brand.Yolk) } } }
                drawRect(Deck2, Offset(0f, y), Size(side, th)); val ic = if (tr.audio) (if (tr.off) Ic.Mic else Ic.Music) else if (tr.off) Ic.EyeOff else Ic.Eye
                translate(side / 2 - 9.dp.toPx(), y + th / 2 - 9.dp.toPx()) { inset(0f, 0f, size.width - 18.dp.toPx(), size.height - 18.dp.toPx()) { drawIc(ic, if (tr.off) Dim.copy(alpha = 0.5f) else Txt) } }
            } }
            drawLine(Color.White, Offset(mid, 0f), Offset(mid, size.height), 2.dp.toPx()); drawPath(Path().apply { moveTo(mid - 6.dp.toPx(), 0f); lineTo(mid + 6.dp.toPx(), 0f); lineTo(mid, 9.dp.toPx()); close() }, Color.White)
        }
    }
}

@Composable
private fun Tool(ic: Ic, l: String, on: Boolean = false, enabled: Boolean = true, go: () -> Unit) = Column(Modifier.width(62.dp).height(58.dp).press(enabled, go).semantics { contentDescription = com.risha.studio.ui.tr(l) }.graphicsLayer { alpha = if (enabled) 1f else 0.35f }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
    Icon(ic, if (on) Brand.Yolk else Txt, 21.dp); Text(l, color = if (on) Brand.Yolk else Txt, fontSize = 10.sp, maxLines = 1, modifier = Modifier.padding(top = 4.dp)) }

@Composable
private fun Tools(st: FilmState, panel: String?, open: (String) -> Unit, onScene: () -> Unit, onImage: () -> Unit, onVideo: () -> Unit, onSound: () -> Unit) {
    val c = st.clip
    val ctx = LocalContext.current
    val srtIn = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { u: Uri? ->
        if (u != null) runCatching {
            val text = ctx.contentResolver.openInputStream(u)!!.use { s -> s.readBytes().also { require(it.size <= 4_000_000) { "ملف الترجمة كبير" } } }.toString(Charsets.UTF_8)
            val lines = Srt.parse(text)
            st.change(Srt.addTo(st.film, lines)); st.note = "انضافت ${lines.size} جملة ترجمة"
        }.onFailure { st.note = it.message ?: "ما انقرا ملف الترجمة" }
    }
    val srtOut = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/x-subrip")) { u: Uri? ->
        if (u != null) runCatching { ctx.contentResolver.openOutputStream(u)!!.use { it.write(Srt.write(Srt.of(st.film)).toByteArray()) }; st.note = "انحفظ ملف الترجمة" }.onFailure { st.note = "ما انحفظ: ${it.message}" }
    }
    AnimatedContent(c != null, transitionSpec = { (fadeIn() + slideInVertically { it / 3 }) togetherWith fadeOut() }, label = "tools", modifier = Modifier.fillMaxWidth().background(Night)) { some ->
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp)) {
            if (!some || c == null) {
                Tool(Ic.Character, "شخصية", go = onScene); Tool(Ic.Video, "فيديو", go = onVideo); Tool(Ic.Image, "صورة", go = onImage); Tool(Ic.Music, "صوت", go = onSound)
                Tool(Ic.Pen, "نص") { st.addTitle("اكتب هنا") }; Tool(Ic.Fill, "لون") { st.addColor(0xFF1B2430.toInt()) }
                Tool(Ic.Speak, "ترجمة") { st.addTitle("نص تحت", TitleStyle("plex", 0.05f, box = 0x99000000.toInt(), anim = "fade", shadow = false), 0.40f) }
                Tool(Ic.Download, "استيراد SRT") { srtIn.launch(arrayOf("*/*")) }; Tool(Ic.Export, "تصدير SRT", enabled = Srt.of(st.film).isNotEmpty()) { srtOut.launch("${st.film.name}.srt") }
                Tool(Ic.Layers, "مسار صورة") { st.change(st.film.addTrack(false)) }; Tool(Ic.Track, "مسار صوت") { st.change(st.film.addTrack(true)) }
            } else {
                val j = st.now - c.start; val inside = j in 1 until c.len
                Tool(Ic.Scissors, "قص", enabled = inside) { st.film.split(c.id, st.now)?.let { (f, id) -> st.change(f); st.sel = id } }
                Tool(Ic.Trash, "حذف") { st.change(st.film.remove(c.id)) }
                Tool(Ic.Link, "حذف ولَم") { st.change(st.film.remove(c.id, true)) }
                Tool(Ic.Copy, "نسخ") { val (f, id) = st.film.duplicate(c.id); st.change(f); st.sel = id }
                if (c.kind == "title") Tool(Ic.Pen, "النص", panel == "text") { open("text") }
                if (c.kind == "color") Tool(Ic.Fill, "اللون", panel == "fill") { open("fill") }
                if (c.kind == "scene") Tool(Ic.Layers, "الخلفية", panel == "back") { open("back") }
                if (c.timed) Tool(Ic.Speed, "السرعة", panel == "speed") { open("speed") }
                if (c.visual) { Tool(Ic.Key, "الحركة", panel == "move") { open("move") }; Tool(Ic.Palette, "الألوان", panel == "grade") { open("grade") }; Tool(Ic.Flip, "الانتقال", panel == "trans") { open("trans") }; Tool(Ic.Wand, "الدمج", panel == "blend") { open("blend") } }
                if (c.sound) Tool(Ic.Music, "الصوت", panel == "sound") { open("sound") }
                if (c.timed && c.visual) Tool(Ic.Pause, "تجميد", enabled = inside) { st.film.freeze(c.id, st.now, st.film.fps)?.let { (f, id) -> st.change(f); st.sel = id } }
            }
        }
    }
}

@Composable
private fun Slide(st: FilmState, l: String, v: Float, r: ClosedFloatingPointRange<Float>, show: (Float) -> String = { "%.0f".format(java.util.Locale.US, it * 100) }, reset: Float? = 0f, set: (Float) -> Unit) = Row(Modifier.fillMaxWidth().height(38.dp), verticalAlignment = Alignment.CenterVertically) {
    Text(l, color = Txt, fontSize = 12.sp, modifier = Modifier.width(74.dp).then(if (reset != null) Modifier.clickable { set(reset) } else Modifier))
    Slider(v.coerceIn(r), { st.grab(); set(it) }, Modifier.weight(1f), valueRange = r, onValueChangeFinished = { st.drop() }, colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = Brand.SunnyOrange, inactiveTrackColor = Deck2)); Text(show(v), color = Dim, fontSize = 11.sp, modifier = Modifier.width(44.dp).padding(start = 6.dp)) }

@Composable
private fun Chips(l: List<Pair<String, String>>, cur: String, set: (String) -> Unit) = Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) { l.forEach { (k, n) -> val on = k == cur
    Text(n, color = if (on) Color(0xFF1B2430) else Txt, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.clip(feather(12)).background(if (on) Brand.Yolk else Deck2).clickable { set(k) }.padding(horizontal = 13.dp, vertical = 8.dp)) } }

private val inks = listOf(0xFFFFFFFF, 0xFF1B2430, 0xFFDC3A30, 0xFFFFB52E, 0xFF2F8F6B, 0xFF2B7FC4, 0xFF8E1B4A, 0xFF7A4CC2, 0xFFFFD9C2, 0xFF000000).map { it.toInt() }
@Composable
private fun Inks(cur: Int, none: Boolean = false, set: (Int) -> Unit) = Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
    if (none) Box(Modifier.size(32.dp).clip(CircleShape).border(2.dp, if (cur == 0) Brand.Yolk else Dim, CircleShape).clickable { set(0) }, contentAlignment = Alignment.Center) { Icon(Ic.Close, Dim, 14.dp) }
    inks.forEach { c -> Box(Modifier.size(32.dp).clip(CircleShape).background(Color(c)).border(if (c == cur) 3.dp else 1.dp, if (c == cur) Brand.Yolk else Color(0x55FFFFFF), CircleShape).clickable { set(c) }) } }

@Composable
private fun Panel(st: FilmState, c: Clip, k: String) = Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 8.dp)) {
    val j = (st.now - c.start).coerceIn(0, c.len); val jf = j.toFloat()
    when (k) {
        "text" -> { OutlinedTextField(c.text, { v -> st.edit { it.copy(text = v, name = v.take(24)) } }, Modifier.fillMaxWidth(), textStyle = TextStyle(color = Txt, fontFamily = Cairo), colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Brand.Yolk, unfocusedBorderColor = Deck2), maxLines = 3)
            fun s(f: (TitleStyle) -> TitleStyle) = st.edit { it.copy(style = f(it.style)) }
            Chips(listOf("lalezar" to "خط العنوان", "plex" to "خط نظيف", "cairo" to "خط كايرو"), c.style.font) { v -> s { it.copy(font = v) } }
            Slide(st, "الحجم", c.style.size, 0.03f..0.35f, reset = 0.11f) { v -> s { it.copy(size = v) } }
            Chips(listOf("none" to "ثابت", "pop" to "ينط", "rise" to "يصعد", "fade" to "يظهر", "words" to "كلمة كلمة", "wipe" to "ينكتب", "wave" to "يتموج"), c.style.anim) { v -> s { it.copy(anim = v) }; st.seek(c.start.toFloat()); st.play() }
            Text("لون الكتابة", color = Dim, fontSize = 11.sp); Inks(c.style.color) { v -> s { it.copy(color = v) } }
            Text("الحدود", color = Dim, fontSize = 11.sp); Inks(if (c.style.strokeW > 0) c.style.stroke else 0, true) { v -> s { it.copy(stroke = v, strokeW = if (v == 0) 0f else 0.16f) } }
            Text("خلف الكتابة", color = Dim, fontSize = 11.sp); Inks(c.style.box, true) { v -> s { it.copy(box = v) } } }
        "fill" -> Inks(c.color) { v -> st.edit { it.copy(color = v) } }
        "back" -> { Row(verticalAlignment = Alignment.CenterVertically) { Text("بدون خلفية (شفافة)", color = Txt, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f)); Switch(c.clear, { v -> if (!v) st.edit { it.copy(clear = false) } else st.edit { it.copy(clear = true) } }) }
            if (c.clear) { Text("الطبقات الي تبين:", color = Dim, fontSize = 12.sp); val ls by produceState<List<Pair<Long, String>>>(emptyList(), c.path) { value = withContext(Dispatchers.IO) { st.layersOf(c) } }
                ls.forEach { (id, n) -> val on = id !in c.hide; Row(Modifier.fillMaxWidth().height(36.dp).clickable { st.edit { it.copy(hide = if (on) it.hide + id else it.hide - id) } }, verticalAlignment = Alignment.CenterVertically) { Icon(if (on) Ic.Eye else Ic.EyeOff, if (on) Brand.Yolk else Dim, 18.dp); Text(n, color = if (on) Txt else Dim, fontSize = 13.sp, maxLines = 1, modifier = Modifier.padding(start = 10.dp)) } } } }
        "speed" -> { Slide(st, "السرعة", ln(max(0.1f, c.speed)), ln(0.1f)..ln(8f), { "×%.2f".format(java.util.Locale.US, c.speed) }, null) { v -> val base = st.held() ?: st.film; st.change(base.speed(c.id, exp(v).let { q -> listOf(0.25f, 0.5f, 1f, 2f, 4f).firstOrNull { abs(it - q) < it * 0.05f } ?: q })) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { Chips(listOf("f" to "عادي", "r" to "معكوس"), if (c.reverse) "r" else "f") { v -> st.edit { it.copy(reverse = v == "r") } } }
            Row(verticalAlignment = Alignment.CenterVertically) { Text("يتكرر بدون نهاية", color = Txt, fontSize = 13.sp, modifier = Modifier.weight(1f)); Switch(c.loop, { v -> st.edit { it.copy(loop = v, len = if (v) it.len else min(it.len, it.copy(loop = false).maxLen(st.film.fps))) } }) } }
        "move" -> { val keyed = c.keyFrames().contains(j)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.press { val ks = listOf("x", "y", "scale", "rot", "alpha"); st.edit { q -> var r = q; for (n in ks) r = r.with(n, if (keyed) r.chan(n).drop(j) else r.chan(n).let { ch -> ch.set(j, ch.at(jf), true) }); r } }.clip(feather(12)).background(if (keyed) Brand.Yolk else Deck2).padding(horizontal = 14.dp, vertical = 9.dp)) { Text(if (keyed) "شيل المفتاح" else "حط مفتاح هنا", color = if (keyed) Color(0xFF1B2430) else Txt, fontSize = 12.sp, fontWeight = FontWeight.Bold) }
                Text("  حط مفتاح، امشي بالوقت، وحرّك المقطع", color = Dim, fontSize = 11.sp, maxLines = 2) }
            fun s(n: String, v: Float) = st.edit { it.with(n, it.chan(n).set(j, v)) }
            Slide(st, "الحجم", c.scale.at(jf), 0.05f..4f, reset = 1f) { s("scale", it) }; Slide(st, "أفقي", c.x.at(jf), -1f..1f) { s("x", it) }; Slide(st, "عمودي", c.y.at(jf), -1f..1f) { s("y", it) }; Slide(st, "الدوران", c.rot.at(jf), -180f..180f, { "%.0f°".format(java.util.Locale.US, it) }) { s("rot", it) }; Slide(st, "الشفافية", c.alpha.at(jf), 0f..1f, reset = 1f) { s("alpha", it) }
            if (keyed) Chips(listOf("smooth" to "ناعم", "linear" to "ثابت السرعة", "back" to "يتعدى ويرجع", "bounce" to "ينط", "hold" to "يوكف"), c.scale.keys.firstOrNull { it.f == j }?.ease ?: "smooth") { e -> st.edit { q -> var r = q; for (n in Clip.CHANS) r = r.with(n, r.chan(n).let { ch -> ch.copy(keys = ch.keys.map { if (it.f == j) it.copy(ease = e) else it }) }); r } }
            Chips(listOf("a" to "بمقاس الشاشة", "b" to "يملي الشاشة", "c" to "مراية"), if (c.fill) "b" else "a") { v -> st.edit { if (v == "c") it.copy(flip = !it.flip) else it.copy(fill = v == "b") } } }
        "grade" -> { val g = c.grade; fun s(q: Grade) = st.edit { it.copy(grade = q) }
            Chips(listOf("0" to "الأصلي", "1" to "غروب", "2" to "ليل", "3" to "كارتون", "4" to "قديم", "5" to "أبيض وأسود"), "") { v -> s(when (v) { "1" -> Grade(0.05f, 0.1f, 0.2f, 0.7f, 0.15f); "2" -> Grade(-0.35f, 0.15f, -0.25f, -0.8f, vignette = 0.5f); "3" -> Grade(0.06f, 0.22f, 0.45f); "4" -> Grade(0f, -0.1f, -0.45f, 0.45f, fade = 0.6f, vignette = 0.4f); "5" -> Grade(contrast = 0.15f, sat = -1f); else -> Grade() }) }
            Slide(st, "الإضاءة", g.light, -1f..1f) { s(g.copy(light = it)) }; Slide(st, "التباين", g.contrast, -1f..1f) { s(g.copy(contrast = it)) }; Slide(st, "التشبع", g.sat, -1f..1f) { s(g.copy(sat = it)) }; Slide(st, "دافئ/بارد", g.warm, -1f..1f) { s(g.copy(warm = it)) }; Slide(st, "أخضر/وردي", g.tint, -1f..1f) { s(g.copy(tint = it)) }; Slide(st, "لف الألوان", g.hue, -1f..1f) { s(g.copy(hue = it)) }; Slide(st, "باهت", g.fade, 0f..1f) { s(g.copy(fade = it)) }; Slide(st, "تعتيم الحواف", g.vignette, 0f..1f) { s(g.copy(vignette = it)) } }
        "trans" -> { val p = st.film.before(c); Text(if (p != null) "من «${p.name}» لهذا المقطع" else "دخول المقطع", color = Dim, fontSize = 12.sp)
            Chips(filmTransitions, c.trans) { v -> st.edit { it.copy(trans = v) }; if (v != "cut") { st.seek(max(0, c.start - 6).toFloat()); st.play() } }
            if (c.trans != "cut") Slide(st, "المدة", c.transLen.toFloat(), 2f..max(3f, min(c.len, st.film.fps * 3).toFloat()), { "%.1fث".format(java.util.Locale.US, it / st.film.fps) }, null) { v -> st.edit { it.copy(transLen = v.toInt()) } }
            Slide(st, "يظهر", c.fadeIn.toFloat(), 0f..max(1f, min(c.len / 2, st.film.fps * 3).toFloat()), { "%.1fث".format(java.util.Locale.US, it / st.film.fps) }) { v -> st.edit { it.copy(fadeIn = v.toInt()) } }; Slide(st, "يختفي", c.fadeOut.toFloat(), 0f..max(1f, min(c.len / 2, st.film.fps * 3).toFloat()), { "%.1fث".format(java.util.Locale.US, it / st.film.fps) }) { v -> st.edit { it.copy(fadeOut = v.toInt()) } } }
        "blend" -> { Text("طريقة الدمج", color = Dim, fontSize = 11.sp); Chips(listOf("normal" to "عادي", "multiply" to "ضرب", "screen" to "ضوء", "add" to "توهج", "overlay" to "تراكب", "darken" to "أغمق", "lighten" to "أفتح"), c.blend) { v -> st.edit { it.copy(blend = v) } }
            Text("شكل القص", color = Dim, fontSize = 11.sp); Chips(listOf("none" to "كامل", "circle" to "دائرة", "round" to "زوايا ناعمة", "feather" to "ريشة"), c.mask) { v -> st.edit { it.copy(mask = v) } }
            if (c.kind == "video" || c.kind == "image") { Text("شيل لون الخلفية (كروما)", color = Dim, fontSize = 11.sp); Chips(listOf("0" to "بدون", "1" to "أخضر", "2" to "أزرق", "3" to "أبيض"), when (c.keyColor) { 0 -> "0"; 0xFF20B040.toInt() -> "1"; 0xFF1040D0.toInt() -> "2"; else -> "3" }) { v -> st.edit { it.copy(keyColor = when (v) { "1" -> 0xFF20B040.toInt(); "2" -> 0xFF1040D0.toInt(); "3" -> -1; else -> 0 }) } }
                if (c.keyColor != 0) Slide(st, "القوة", c.keyTol, 0.05f..1f, reset = 0.25f) { v -> st.edit { it.copy(keyTol = v) } } } }
        "sound" -> { Slide(st, "المستوى", c.volume.at(jf), 0f..2f, reset = 1f) { v -> st.edit { it.copy(volume = it.volume.set(j, v)) } }
            val on = c.volume.keys.any { it.f == j }; Chips(listOf("k" to if (on) "شيل مفتاح الصوت" else "مفتاح صوت هنا"), if (on) "k" else "") { st.edit { it.copy(volume = if (on) it.volume.drop(j) else it.volume.set(j, it.volume.at(jf), true)) } }
            Slide(st, "يبدي هادي", c.fadeIn.toFloat(), 0f..max(1f, min(c.len / 2, st.film.fps * 5).toFloat()), { "%.1fث".format(java.util.Locale.US, it / st.film.fps) }) { v -> st.edit { it.copy(fadeIn = v.toInt()) } }; Slide(st, "ينتهي هادي", c.fadeOut.toFloat(), 0f..max(1f, min(c.len / 2, st.film.fps * 5).toFloat()), { "%.1fث".format(java.util.Locale.US, it / st.film.fps) }) { v -> st.edit { it.copy(fadeOut = v.toInt()) } }
            Row(verticalAlignment = Alignment.CenterVertically) { Text("ينزل وقت الكلام", color = Txt, fontSize = 13.sp, modifier = Modifier.weight(1f)); Switch(c.duck, { v -> st.edit { it.copy(duck = v) } }) }
            if (c.kind != "scene") Row(verticalAlignment = Alignment.CenterVertically) { Text("يتكرر", color = Txt, fontSize = 13.sp, modifier = Modifier.weight(1f)); Switch(c.loop, { v -> st.edit { it.copy(loop = v, len = if (v) max(it.len, st.film.len - it.start) else min(it.len, it.copy(loop = false).maxLen(st.film.fps))) } }) } }
    }
}

/** شخصية من مشاريعك أو من «شخصياتي»: بخلفيتها أو شفافة. */
@Composable
private fun ScenePicker(store: ProjectStore, onClose: () -> Unit, onPick: (String, String, Boolean) -> Unit) {
    val ctx = LocalContext.current; var clear by remember { mutableStateOf(true) }; val cast = remember { com.risha.studio.home.CastStore(ctx) }
    val all = remember { cast.list().map { m -> Triple(m.name, m.file.path) { cast.thumb(m) } } + store.list().map { e -> Triple(e.name, e.file.path) { store.thumb(e) } } }
    Dialog(onClose) { Column(Modifier.fillMaxWidth().heightIn(max = 560.dp).clip(feather(26)).background(Brand.Card).padding(16.dp)) {
        Text("اختار شخصية أو مشهد", style = MaterialTheme.typography.headlineMedium, color = Brand.DeepPurple)
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp).clip(feather(16)).background(Brand.SoftPeach).padding(4.dp)) { listOf(true to "بدون خلفية", false to "ويا الخلفية").forEach { (v, l) -> val on = v == clear
            Box(Modifier.weight(1f).clip(feather(13)).background(if (on) Brand.SunnyOrange else Color.Transparent).clickable { clear = v }.padding(vertical = 10.dp), contentAlignment = Alignment.Center) { Text(l, color = if (on) Color.White else Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 13.sp) } } }
        if (all.isEmpty()) Text("ماكو مشاريع بعد. ارسم شخصية أو افتح مثال من قسم الأمثلة.", color = Brand.Muted)
        LazyVerticalGrid(GridCells.Adaptive(104.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { items(all.size) { i -> val (n, p, th) = all[i]
            val b by produceState<android.graphics.Bitmap?>(null, p) { value = withContext(Dispatchers.IO) { th() } }
            Column(Modifier.press { onPick(n, p, clear) }.clip(feather(14)).background(Brand.Surface).border(1.dp, Brand.Line, feather(14))) { Box(Modifier.fillMaxWidth().height(82.dp).background(Brand.SoftPeach)) { b?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize()) } }; Text(n, fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Brand.Charcoal, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(6.dp)) } } }
    } }
}

@Composable
private fun ExportSheet(st: FilmState, onClose: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope(); var q by remember { mutableIntStateOf(1080) }; var p by remember { mutableStateOf<Float?>(null) }; var job by remember { mutableStateOf<Job?>(null) }; var msg by remember { mutableStateOf<String?>(null) }; var out by remember { mutableStateOf<java.io.File?>(null) }
    val f = st.film; val k = q / min(f.w, f.h).toFloat(); val w = (f.w * k).roundToInt() / 2 * 2; val h = (f.h * k).roundToInt() / 2 * 2
    AlertDialog(onDismissRequest = { if (p == null) onClose() }, title = { Text("تصدير الفيلم") }, text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { listOf(720 to "720p", 1080 to "1080p", 1440 to "2K", 2160 to "4K").forEach { (v, l) -> FilterChip(q == v, { q = v }, { Text(l, fontSize = 12.sp) }, enabled = p == null) } }
        Text("$w×$h · ${f.fps} إطار بالثانية · ${clock(f.len, f.fps)}", color = Brand.Muted, fontSize = 13.sp)
        p?.let { LinearProgressIndicator({ it }, Modifier.fillMaxWidth(), color = Brand.SunnyOrange); Text("${(it * 100).toInt()}٪", fontSize = 12.sp) }; msg?.let { Text(it, fontSize = 13.sp) } } },
        confirmButton = { if (out != null) TextButton({ runCatching { shareFile(ctx, out!!, "video/mp4") } }) { Text("مشاركة") } else TextButton({ st.stop(); p = 0f; msg = null
            job = scope.launch { val r = withContext(Dispatchers.Default) { runCatching { val me = coroutineContext[Job]!!; val x = FilmExport.export(ctx, f, w, h, { p = it }) { me.isActive }; x to com.risha.studio.export.Exporter.publish(ctx, x, com.risha.studio.export.Format.Mp4) } }
                p = null; r.onSuccess { (x, u) -> out = x; msg = (if (u != null) "انحفظ بالأفلام/Risha" else "جاهز: ${x.name}") + (FilmExport.note?.let { "\n$it" } ?: "") }.onFailure { msg = "ما كمل: ${it.message}" } } }, enabled = p == null && f.len > 0) { Text("ابدأ") } },
        dismissButton = { TextButton({ if (p != null) { job?.cancel(); p = null } else onClose() }) { Text(if (p != null) "أوكف" else "سكّر") } })
}
