package com.risha.studio.live

import android.content.Context
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.export.Exporter
import com.risha.studio.export.Format
import com.risha.studio.export.Mp4Writer
import com.risha.studio.ui.*
import com.risha.studio.workspace.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** كاتب الفيديو الحقيقي: ملف MP4 مؤقت، وبعد ما يكمل يروح لمجلد ريشة. */
class Mp4Sink(private val ctx: Context, val file: File, w: Int, h: Int, fps: Int, rate: Int) : FrameSink {
    private val m = Mp4Writer(file, w, h, fps, bitrate = rate).also { it.start() }
    override fun frame(b: Bitmap, us: Long) = m.frame(Exporter.watermark(ctx, b), us)
    override fun finish() = m.finish()
    override fun cancel() { m.release(); file.delete() }
}

/** حالة المسرح: الإعدادات والكاميرا والتسجيل. منفصلة عن الرسم حتى تنفحص لوحدها. */
class LiveStage(val st: WorkState) {
    private val loaded: String = st.project.summary.meta[META].orEmpty()
    var set by mutableStateOf(StageSetup.of(loaded))
    /** وين تريد تروح الكاميرا، ووين هي هسه. */
    var goal by mutableStateOf(set.cam ?: Cam()); private set
    var cam by mutableStateOf(goal)
    private var placed = set.cam != null
    val master = StageMaster(st.project) { st.frame }
    var size by mutableStateOf(IntSize.Zero)
    var rec by mutableStateOf<StageRecorder?>(null); private set
    var saving by mutableStateOf(false); private set
    var secs by mutableFloatStateOf(0f)
    /** الجهة القصيرة للفيديو. */
    var quality by mutableIntStateOf(720)
    private val screen = StagePainter()
    @Volatile private var recNeed = 0f
    private var uiNeed = 0f

    private val aspect get() = if (size.height > 0) size.width / size.height.toFloat() else 1f
    val wide get() = master.body?.wide ?: 0.5f

    fun open(who: String?) { master.pick(who, st.frame.toFloat()); master.start(); place() }
    fun resized(s: IntSize) { size = s; place() }
    /** أول فتحة: الكاميرا تبيّن كل المجموعة. */
    private fun place() { if (!placed && size.width > 0 && master.body != null) { placed = true; goal = set.home(wide, aspect); cam = goal } }

    fun move(c: Cam) { goal = c }
    fun look(yaw: Float, pitch: Float) { set = set.copy(fly = false); goal = set.look(yaw, pitch, wide, aspect).nearTurn(cam) }
    fun reset() = look(0f, 0.16f)
    fun add(n: Int) {
        val was = set; set = set.copy(count = (set.count + n).coerceIn(1, 5000))
        // إذا الكاميرا بعدها على اللقطة الرئيسية نوسّعها حتى تبيّن الجديد
        if (goal.near(was.home(wide, aspect).nearTurn(goal))) goal = set.home(wide, aspect).nearTurn(cam)
    }
    fun keepView() { val n = generateSequence(1) { it + 1 }.first { k -> set.views.none { it.first == "$k" } }; set = set.copy(views = set.views + ("$n" to goal)) }
    fun goView(i: Int) { set.views.getOrNull(i)?.let { goal = it.second.nearTurn(cam) } }
    fun dropView(i: Int) { set = set.copy(views = set.views.filterIndexed { k, _ -> k != i }) }

    /** خطوة الكاميرا الناعمة. يرجع false من توصل. */
    fun step(dt: Float): Boolean {
        if (cam.near(goal)) { cam = goal; return false }
        cam = cam.toward(goal, 1f - exp(-dt * 16f)); return true
    }

    /** يرسم الشاشة. */
    fun draw(c: android.graphics.Canvas, w: Float, h: Float) {
        val b = master.body ?: return
        uiNeed = screen.draw(c, w, h, cam, set, b, master.sprite)
        master.want(max(uiNeed, recNeed))
    }

    /** مقاس الفيديو بنفس شكل المسرح، حتى الي تشوفه هو الي ينحفظ. */
    fun videoSize(): Pair<Int, Int> {
        val a = aspect.coerceIn(0.4f, 2.5f); var w = if (a >= 1f) quality * a else quality.toFloat(); var h = if (a >= 1f) quality.toFloat() else quality / a
        val k = min(1f, 1920f / max(w, h)); w *= k; h *= k
        return (w / 2).roundToInt() * 2 to (h / 2).roundToInt() * 2
    }

    fun record(w: Int, h: Int, sink: FrameSink, done: (Result<Int>) -> Unit) {
        if (rec != null || saving) return
        val p = StagePainter(); secs = 0f; master.recording = true
        val r = StageRecorder(w, h, 30, sink, { c, ww, hh ->
            val b = master.body
            // نفس كاميرا الشاشة ونفس رسمة الأصل
            if (b == null || master.latest == null) false else { master.hold { s -> recNeed = p.draw(c, ww, hh, cam, set, b, s) }; true }
        }) { res -> ui.post { rec = null; saving = false; master.recording = false; recNeed = 0f; done(res) } }
        rec = r; r.start()
    }
    fun stopRecording() { rec?.let { saving = true; it.stop() } }

    /** يحفظ إعدادات المسرح بالمشروع إذا تغيرت. */
    private var kept = loaded.ifEmpty { null }?.let { set.copy(cam = goal).toJson().toString() }
    fun keep() {
        if (!placed || !st.project.isOpen) return
        val t = set.copy(cam = goal).toJson().toString()
        if (t == kept) return
        if (kept == null && set == StageSetup() && goal == set.home(wide, aspect)) return // فتح وسد بدون تغيير
        kept = t
        st.run { st.project.call("set_meta", obj("key" to META, "value" to t)) }
    }
    fun close() { rec?.stop(); keep(); master.close() }

    private val ui = Handler(Looper.getMainLooper())
    companion object { const val META = "live_stage" }
}

private val HALF = (PI / 2).toFloat()

@Composable
fun LiveStageScreen(st: WorkState, input: CanvasInput, onClose: () -> Unit) {
    val ls = remember(st) { LiveStage(st) }
    val ctx = LocalContext.current; val view = LocalView.current
    var who by remember { mutableStateOf<String?>(null) }
    val cast by produceState<List<Pair<String, String>>?>(null) { value = withContext(Dispatchers.Default) { runCatching { sceneCharacters(st.project) }.getOrDefault(emptyList()) } }
    LaunchedEffect(cast, who) { val c = cast ?: return@LaunchedEffect; ls.open(who ?: c.takeIf { it.size > 1 }?.first()?.first) }
    // الوضع والعرض يرجعون مثل ما جانوا من نطلع
    DisposableEffect(ls) {
        val mode = st.mode; val v = st.view; val init = st.viewInit; val bones = st.showBones
        st.mode = Mode.Animate; st.showBones = ls.set.bones; view.keepScreenOn = true
        onDispose { ls.close(); st.playing = false; st.mode = mode; st.view = v; st.viewInit = init; st.showBones = bones; view.keepScreenOn = false }
    }
    // أي عظمة تتحرك، أي إطار يتغير، أي تراجع: الأصل ينرسم من جديد والنسخ كلها وياه
    LaunchedEffect(ls) { snapshotFlow { Triple(st.tick, st.liveTick, st.frame) }.collect { ls.master.kick() } }
    LaunchedEffect(ls) {
        while (true) {
            snapshotFlow { ls.goal != ls.cam }.first { it }
            var t = withFrameNanos { it }
            while (true) { val n = withFrameNanos { it }; if (!ls.step(((n - t) / 1e9f).coerceIn(0.001f, 0.1f))) break; t = n }
        }
    }
    LaunchedEffect(ls.set, ls.goal, ls.rec == null) { if (ls.rec == null) { delay(1500); if (!st.playing) ls.keep() } }
    LaunchedEffect(ls.rec) { while (ls.rec != null) { ls.secs = (ls.rec?.us ?: 0L) / 1e6f; delay(100) } }

    fun toggleRecord() {
        if (ls.rec != null) { ls.stopRecording(); return }
        val (w0, h0) = ls.videoSize(); val (w, h) = Exporter.fitEncoder(w0, h0)
        val name = st.project.summary.name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "risha" }
        val f = File(File(ctx.cacheDir, "export").apply { mkdirs() }, "${name}_live_${System.currentTimeMillis() / 1000}.mp4")
        val sink = runCatching { Mp4Sink(ctx, f, w, h, 30, (w.toLong() * h * 30 / 5).toInt().coerceIn(4_000_000, 40_000_000)) }
            .onFailure { st.message = "ما بدا التسجيل: ${it.message}" }.getOrNull() ?: return
        ls.record(w, h, sink) { r ->
            r.onFailure { st.message = "ما انحفظ الفيديو: ${it.message}" }
            r.onSuccess {
                kotlin.concurrent.thread {
                    val u = runCatching { Exporter.publish(ctx, f, Format.Mp4) }
                    Handler(Looper.getMainLooper()).post {
                        st.message = when {
                            u.getOrNull() != null -> "انحفظ الفيديو في الأفلام/Risha:\n${f.name}"
                            u.isFailure -> "تم التسجيل بس ما انحفظ بالمعرض: ${u.exceptionOrNull()?.message}"
                            else -> "انحفظ الفيديو:\n${f.path}"
                        }
                    }
                }
            }
        }
    }
    val close = { onClose() }
    BackHandler { if (ls.rec != null) ls.stopRecording() else close() }
    LiveStageLayout(ls, input, cast.orEmpty(), who ?: cast?.firstOrNull()?.first, { who = it }, ::toggleRecord, close)
}

/** يسار: المسرح والكاميرا وجواهم أزرارهم. يمين: الشخصية الأصل بعظامها. الفاصل ينسحب. */
@Composable
fun LiveStageLayout(ls: LiveStage, input: CanvasInput, cast: List<Pair<String, String>>, who: String?, onWho: (String) -> Unit, onRecord: () -> Unit, onClose: () -> Unit) = DarkPanel {
    val st = ls.st
    Column(Modifier.fillMaxSize().background(Pro.Bg).safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().height(44.dp).background(Pro.Bar).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Tap(Ic.Back, "رجوع للمشروع") { onClose() }
            Text("نقل حي", color = Pro.Text, fontWeight = FontWeight.Bold, fontSize = 14.sp, modifier = Modifier.padding(horizontal = 6.dp))
            Tap(Ic.Undo, "تراجع", enabled = st.project.summary.canUndo) { st.run { st.project.undo() } }
            Tap(Ic.Redo, "إعادة", enabled = st.project.summary.canRedo) { st.run { st.project.redo() } }
            Tap(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف الحركة" else "تشغيل الحركة", st.playing) { st.playing = !st.playing }
            val n = st.project.summary.frames
            Slider(st.frame.toFloat(), { st.playing = false; st.frame = it.roundToInt().coerceIn(0, max(0, n - 1)) }, valueRange = 0f..max(1f, n - 1f), modifier = Modifier.width(150.dp).height(30.dp))
            Text("${st.frame}", color = Pro.Text, fontSize = 11.sp, modifier = Modifier.width(34.dp).padding(horizontal = 4.dp))
            if (cast.size > 1) cast.forEach { (k, v) -> FilterChip(who == k, { if (ls.rec == null) onWho(k) }, { Text(v, fontSize = 11.sp) }, modifier = Modifier.padding(horizontal = 3.dp)) }
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val wide = maxWidth > maxHeight
            val whole = if (wide) constraints.maxWidth else constraints.maxHeight
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                val split = ls.set.split
                val bar = Modifier.background(Pro.Line).pointerInput(wide, whole) {
                    detectDragGestures { ch, d -> ch.consume(); ls.set = ls.set.copy(split = (ls.set.split + (if (wide) d.x else d.y) / whole).coerceIn(0.2f, 0.8f)) }
                }
                if (wide) Row(Modifier.fillMaxSize()) {
                    StageSide(ls, onRecord, Modifier.weight(split).fillMaxHeight())
                    Box(bar.width(14.dp).fillMaxHeight(), Alignment.Center) { Box(Modifier.size(3.dp, 40.dp).clip(CircleShape).background(Pro.Text)) }
                    RigSide(ls, input, Modifier.weight(1f - split).fillMaxHeight())
                } else Column(Modifier.fillMaxSize()) {
                    StageSide(ls, onRecord, Modifier.weight(split).fillMaxWidth())
                    Box(bar.height(14.dp).fillMaxWidth(), Alignment.Center) { Box(Modifier.size(40.dp, 3.dp).clip(CircleShape).background(Pro.Text)) }
                    RigSide(ls, input, Modifier.weight(1f - split).fillMaxWidth())
                }
            }
        }
    }
}

@Composable
private fun Tap(ic: Ic, label: String, on: Boolean = false, enabled: Boolean = true, onClick: () -> Unit) = ToolButton(ic, label, on, enabled, tint = Pro.Text, onClick = onClick)

/** الشخصية الأصل: نفس لوحة المشروع ونفس أداة العظام. */
@Composable
private fun RigSide(ls: LiveStage, input: CanvasInput, modifier: Modifier) {
    val st = ls.st; val body = ls.master.body
    var box by remember { mutableStateOf(IntSize.Zero) }
    fun fit() {
        val b = body ?: return; if (box.width <= 0) return
        val k = min(box.width / (b.width * 1.5f), box.height / (b.height * 1.25f)).coerceIn(0.02f, 40f)
        st.view = View(box.width / 2f - b.ax * k, box.height / 2f - (b.floorY - b.height / 2f) * k, k)
        st.viewInit = true
    }
    LaunchedEffect(body, box) { fit() }
    Column(modifier) {
        Box(Modifier.weight(1f).fillMaxWidth().clipToBounds().background(Pro.Stage).onSizeChanged { box = it }) {
            DocCanvas(st, input, { st.view = it })
            JoystickOverlay(st)
            Tag("الشخصية الأصل", Modifier.align(Alignment.TopEnd))
        }
        Row(Modifier.fillMaxWidth().background(Pro.Bar).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp, vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
            Tap(if (st.showBones) Ic.Eye else Ic.EyeOff, if (st.showBones) "إخفاء العظام" else "إظهار العظام", st.showBones) { st.showBones = !st.showBones; ls.set = ls.set.copy(bones = st.showBones) }
            PoseMode.entries.forEach { m -> Tap(when (m) { PoseMode.Rotate -> Ic.Rig; PoseMode.Ik -> Ic.Ik; PoseMode.Move -> Ic.Move }, m.label, st.poseMode == m) { st.poseMode = m } }
            Tap(Ic.Joystick, "عصي الوجه والحركة", st.showControllers) { st.showControllers = !st.showControllers }
            Tap(Ic.Zoom, "الشخصية بالوسط") { fit() }
            Text(st.selBone?.let { id -> st.project.summary.bones.firstOrNull { it.id == id }?.name } ?: "المس عظمة واسحبها", color = Pro.Text, fontSize = 11.sp, modifier = Modifier.padding(horizontal = 6.dp))
        }
    }
}

@Composable
private fun Tag(text: String, modifier: Modifier) = Text(text, modifier.padding(8.dp).clip(RoundedCornerShape(8.dp)).background(Color(0x99000000)).padding(horizontal = 8.dp, vertical = 2.dp), color = Color.White, fontSize = 11.sp)

@Composable
private fun StageSide(ls: LiveStage, onRecord: () -> Unit, modifier: Modifier) {
    var more by remember { mutableStateOf(false) }
    val rec = ls.rec
    Column(modifier) {
        Box(Modifier.weight(1f).fillMaxWidth().clipToBounds().background(Pro.Stage).then(if (rec != null) Modifier.border(3.dp, Brand.RoosterRed) else Modifier).onSizeChanged { ls.resized(it) }) {
            Canvas(Modifier.fillMaxSize().stageTouch(ls)) { drawIntoCanvas { ls.draw(it.nativeCanvas, size.width, size.height) } }
            Tag(if (ls.set.fly) "كاميرا حرة: لف بإصبع، وامشي بإصبعين" else "كاميرا المسرح", Modifier.align(Alignment.TopStart))
            if (rec != null) Tag((if (rec.paused) "متوقف مؤقتاً " else "تسجيل ") + "%.1f".format(java.util.Locale.US, ls.secs) + " ث", Modifier.align(Alignment.TopEnd))
            if (ls.saving) CircularProgressIndicator(Modifier.align(Alignment.Center))
            ls.master.problem?.let { Text(it, Modifier.align(Alignment.Center).padding(20.dp), color = Brand.RoosterRed, fontSize = 13.sp) }
            if (ls.set.fly) FlyPad(ls, Modifier.align(Alignment.BottomEnd).padding(8.dp))
            if (more) StageSettings(ls, Modifier.align(Alignment.BottomCenter)) { more = false }
        }
        Row(Modifier.fillMaxWidth().background(Pro.Bar).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp, vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
            Tap(Ic.Minus, "نقّص شخصية", enabled = ls.set.count > 1) { ls.add(-1) }
            Text("${ls.set.count}", color = Pro.Text, fontWeight = FontWeight.Bold, fontSize = 16.sp, modifier = Modifier.padding(horizontal = 6.dp))
            Tap(Ic.Plus, "زيد شخصية") { ls.add(1) }
            Spacer(Modifier.width(6.dp))
            Row(Modifier.clip(RoundedCornerShape(50)).background(Brand.RoosterRed).clickable(enabled = !ls.saving) { onRecord() }.padding(horizontal = 12.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(11.dp).clip(if (rec != null) RoundedCornerShape(2.dp) else CircleShape).background(Color.White)); Spacer(Modifier.width(6.dp))
                Text(if (rec != null) "وگف واحفظ" else "سجّل فيديو", color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
            if (rec != null) Tap(if (rec.paused) Ic.Play else Ic.Pause, if (rec.paused) "كمّل التسجيل" else "توقيف مؤقت", rec.paused) { rec.pause(!rec.paused) }
            Spacer(Modifier.width(6.dp))
            Tap(Ic.Turn, "كاميرا تدور حولهم", !ls.set.fly) { ls.set = ls.set.copy(fly = false) }
            Tap(Ic.Viewer, "كاميرا حرة بينهم", ls.set.fly) { ls.set = ls.set.copy(fly = true) }
            Tap(Ic.Zoom, "رجّع الكاميرا") { ls.reset() }
            Tap(Ic.Settings, "المسافات والمسرح", more) { more = !more }
            VIEWS.forEach { (t, y, p) -> AssistChip({ ls.look(y, p) }, { Text(t, fontSize = 11.sp) }, modifier = Modifier.padding(horizontal = 3.dp)) }
            AssistChip({ ls.keepView() }, { Text("احفظ اللقطة", fontSize = 11.sp) }, modifier = Modifier.padding(horizontal = 3.dp))
            ls.set.views.forEachIndexed { i, v ->
                InputChip(false, { ls.goView(i) }, { Text("لقطة ${v.first}", fontSize = 11.sp) }, modifier = Modifier.padding(horizontal = 3.dp),
                    trailingIcon = { Box(Modifier.size(18.dp).clickable { ls.dropView(i) }) { Icon(Ic.Close, Pro.Text, 14.dp, Modifier.align(Alignment.Center)) } })
            }
        }
    }
}
private val VIEWS = listOf(Triple("گدام", 0f, 0.05f), Triple("جنب", HALF, 0.05f), Triple("ورا", 2 * HALF, 0.05f), Triple("فوك", 0f, Cam.TOP), Triple("زاوية", 0.65f, 0.42f))

/** مشي الكاميرا الحرة: ضغطة مستمرة. */
@Composable
private fun FlyPad(ls: LiveStage, modifier: Modifier) {
    @Composable fun key(ic: Ic, label: String, ahead: Float, side: Float) {
        var down by remember { mutableStateOf(false) }
        LaunchedEffect(down) { var t = withFrameNanos { it }; while (down) { val n = withFrameNanos { it }; val d = (n - t) / 1e9f * 1.6f; ls.move(ls.goal.walk(ahead * d, side * d)); t = n } }
        Box(Modifier.size(40.dp).clip(CircleShape).background(Color(if (down) 0xCC1E88E5 else 0x99000000)).semantics { contentDescription = label }.pointerInput(Unit) { awaitEachGesture { awaitPointerEvent().changes.forEach { it.consume() }; down = true; do { val e = awaitPointerEvent(); e.changes.forEach { it.consume() } } while (e.changes.any { it.pressed }); down = false } }, Alignment.Center) { Icon(ic, Color.White, 20.dp, if (side < 0) Modifier.graphicsLayer { scaleX = -1f } else Modifier) }
    }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        key(Ic.Up, "لگدام", 1f, 0f)
        Row(horizontalArrangement = Arrangement.spacedBy(44.dp)) { key(Ic.Arrow, "يسار", 0f, -1f); key(Ic.Arrow, "يمين", 0f, 1f) }
        key(Ic.Down, "لورا", -1f, 0f)
    }
}

/** إيماءات الكاميرا: على لوح المسرح بس، فما تتعارك ويا أدوات العظام. */
private fun Modifier.stageTouch(ls: LiveStage) = pointerInput(ls) {
    awaitEachGesture {
        var ev = awaitPointerEvent(); var n = 0; var x = 0f; var y = 0f; var d = 0f
        while (true) {
            val p = ev.changes.filter { it.pressed }
            if (p.isEmpty()) break
            val two = p.take(2); val cx = two.map { it.position.x }.average().toFloat(); val cy = two.map { it.position.y }.average().toFloat()
            val dd = if (two.size == 2) hypot(two[0].position.x - two[1].position.x, two[0].position.y - two[1].position.y) else 0f
            // إصبع زاد أو نقص: نبدي من مكانه الجديد حتى الكاميرا ما تنط
            if (two.size == n) {
                val fly = ls.set.fly; val c = ls.goal
                if (n == 1) ls.move(c.drag(cx - x, cy - y, fly))
                else {
                    var g = c.pan(cx - x, cy - y, Lens(c, size.width.toFloat(), size.height.toFloat()).focal)
                    if (d > 8f && dd > 8f) g = g.zoom((dd / d).coerceIn(0.7f, 1.4f), fly)
                    ls.move(g)
                }
            }
            n = two.size; x = cx; y = cy; d = dd
            ev.changes.forEach { it.consume() }
            ev = awaitPointerEvent()
        }
    }
}

@Composable
private fun StageSettings(ls: LiveStage, modifier: Modifier, onClose: () -> Unit) {
    val s = ls.set
    Column(modifier.fillMaxWidth().heightIn(max = 260.dp).background(Pro.Bar2.copy(alpha = 0.96f)).verticalScroll(rememberScrollState()).padding(horizontal = 10.dp, vertical = 6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("توزيع الشخصيات والمسرح", color = Pro.Text, fontWeight = FontWeight.Bold, fontSize = 13.sp, modifier = Modifier.weight(1f)); Tap(Ic.Close, "إغلاق") { onClose() }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("العدد", color = Pro.Text, fontSize = 12.sp)
            listOf(1, 3, 6, 12, 24).forEach { n -> FilterChip(s.count == n, { ls.add(n - s.count) }, { Text("$n", fontSize = 11.sp) }) }
        }
        LabeledSlider("بكل صف", s.perRow.toFloat(), 1f..24f, "${s.perRow}") { ls.set = ls.set.copy(perRow = it.roundToInt()) }
        LabeledSlider("المسافة", s.gap, StageSetup.GAP, "${(s.gap * 100).roundToInt()}٪") { ls.set = ls.set.copy(gap = it) }
        LabeledSlider("بين الصفوف", s.rowGap, StageSetup.ROW, "${(s.rowGap * 100).roundToInt()}٪") { ls.set = ls.set.copy(rowGap = it) }
        LabeledSlider("اتجاه الصف", s.angle, -180f..180f, "${s.angle.roundToInt()}°") { ls.set = ls.set.copy(angle = it) }
        LabeledSlider("يمين ويسار", s.cx, StageSetup.MOVE, "%.1f".format(java.util.Locale.US, s.cx)) { ls.set = ls.set.copy(cx = it) }
        LabeledSlider("گدام وورا", s.cz, StageSetup.MOVE, "%.1f".format(java.util.Locale.US, s.cz)) { ls.set = ls.set.copy(cz = it) }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            FilterChip(s.facing, { ls.set = ls.set.copy(facing = !s.facing) }, { Text("يباوعون على الكاميرا", fontSize = 11.sp) })
            FilterChip(s.grid, { ls.set = ls.set.copy(grid = !s.grid) }, { Text("خطوط الأرض", fontSize = 11.sp) })
            FilterChip(s.shadow, { ls.set = ls.set.copy(shadow = !s.shadow) }, { Text("الظل", fontSize = 11.sp) })
            listOf(720, 1080).forEach { q -> FilterChip(ls.quality == q, { if (ls.rec == null) ls.quality = q }, { Text("فيديو $q", fontSize = 11.sp) }) }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            Floor.ALL.forEachIndexed { i, f -> FilterChip(s.floor == i, { ls.set = ls.set.copy(floor = i) }, { Text(f.name, fontSize = 11.sp) }) }
        }
        TextButton({ ls.set = StageSetup(count = s.count, split = s.split, bones = s.bones, views = s.views); ls.reset() }) { Text("رجّع التوزيع الأصلي", fontSize = 12.sp) }
    }
}
