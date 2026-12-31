package com.risha.studio.production

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioEdit
import com.risha.studio.export.AudioMix
import com.risha.studio.ui.*
import com.risha.studio.workspace.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

// نفس ألوان مساحة العمل بالمحرك
private val NIGHT get() = Pro.Bg
private val PANEL get() = Pro.Bar
private val INK get() = Pro.Text
private val DIM get() = Pro.Dim
private val ACCENT get() = Pro.Accent

private enum class Touch(val label: String, val icon: Ic) { Bone("حرّك العظام", Ic.Bone), Character("انقل الشخصية", Ic.Move), Image("انقل الصورة", Ic.Image) }
private enum class Sheet { None, Add, Speak, Talk, Camera, Poses }

/** قسم «تحريك وإنتاج»: شاشة عرضية ليلية. يسار: الاستيراد. وسط: المشهد. يمين: الشخصيات وعظامها. جوه: الخط الزمني. */
@Composable
fun ProductionScreen(st: WorkState, ctl: CanvasInput, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val ps = remember(st) { ProductionState() }
    val scope = rememberCoroutineScope()
    var touch by remember { mutableStateOf(Touch.Bone) }
    var sheet by remember { mutableStateOf(Sheet.None) }
    var copied by remember { mutableStateOf<JSONObject?>(null) }
    var bones by remember { mutableStateOf(true) }
    var boneStatus by remember { mutableStateOf(false) }
    var tools by remember { mutableStateOf(false) }
    var stage by remember { mutableStateOf(androidx.compose.ui.unit.IntSize.Zero) }

    remember(st.tick, st.audioRev) { ps.reload(st); 0 }
    LaunchedEffect(ps.clips) { withContext(Dispatchers.Default) { ps.loadWaves(ctx, st, ps.clips) } }

    // الدخول: وضع التحريك وبدون طبقات البصل؛ والخروج يرجّع كلشي مثل ما كان
    DisposableEffect(st) {
        val mode = st.mode; val onion = st.onion; val show = st.showBones
        val light = Pro.light; Pro.light = false
        val act = ctx as? android.app.Activity
        val orientation = act?.requestedOrientation
        act?.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        st.playing = false; st.mode = Mode.Animate; st.onion = false; st.viewInit = false
        onDispose {
            Pro.light = light
            st.playing = false; st.mode = mode; st.onion = onion; st.showBones = show
            st.boneFilter = null; st.selBone = null; st.viewInit = false
            if (orientation != null) act.requestedOrientation = orientation
        }
    }
    val playingLight = st.playing && ps.light
    SideEffect {
        val filter = ps.rig?.bones?.toSet()
        if (st.boneFilter != filter) st.boneFilter = filter
        val show = bones && !playingLight && touch == Touch.Bone
        if (st.showBones != show) st.showBones = show
        if (st.mode != Mode.Animate) st.mode = Mode.Animate
    }
    BackHandler { if (ps.arrange) ps.arrange = false else if (boneStatus) boneStatus = false else onClose() }

    fun launch(label: String, work: suspend () -> Unit) {
        scope.launch {
            ps.busy = label
            try { work() } catch (e: Throwable) { st.message = e.message ?: e.toString() }
            ps.busy = null; ps.reload(st)
        }
    }
    fun importImage(uri: android.net.Uri) = launch("دا يستورد الصورة…") {
        val (name, bmp) = withContext(Dispatchers.IO) { MediaImport.name(ctx, uri) to MediaImport.image(ctx, uri) }
        st.addImageLayer(name, bmp); ps.imageId = st.layerId
        touch = Touch.Image
    }
    fun importAudio(uri: android.net.Uri) = launch("دا يستورد الصوت…") {
        val start = st.frame
        withContext(Dispatchers.IO) {
            val data = MediaImport.bytes(ctx, uri)
            AudioMix.add(st.project, MediaImport.name(ctx, uri), ctx.contentResolver.getType(uri) ?: "audio/*", data, start.toFloat())
        }
        st.audioRev++; ps.reload(st); ps.clipId = ps.clips.maxByOrNull { it.id }?.id
    }
    fun importVideo(uri: android.net.Uri) = launch("دا يستورد الفيديو…") {
        val start = st.frame; val fps = st.project.summary.fps
        val (v, sound) = withContext(Dispatchers.Default) {
            val v = MediaImport.video(ctx, uri, fps, start) { p -> ps.busy = "دا يقرأ الفيديو ${(p * 100).toInt()}٪" }
            v to runCatching { AudioMix.decodePart(ctx, uri, 0f, v.seconds) }.getOrNull()
        }
        MediaImport.addVideo(st.project, v, MediaImport.name(ctx, uri), sound, start)
        st.audioRev++
        if (v.cut) st.message = "انأخذت أول ٢٠ ثانية من الفيديو"
    }
    val pickImage = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { it?.let(::importImage) }
    val pickVideo = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { it?.let(::importVideo) }
    val pickAudio = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::importAudio) }
    val pickFile = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val type = ctx.contentResolver.getType(uri).orEmpty()
            when {
                type.startsWith("image/") -> importImage(uri)
                type.startsWith("video/") -> importVideo(uri)
                else -> importAudio(uri)
            }
        }
    }

    val fps = st.project.summary.fps.coerceAtLeast(1)
    val rig = ps.rig
    fun who(): String? = rig?.let { r -> val n = runCatching { (st.project.query("characters", JSONObject()) as JSONArray).length() }.getOrDefault(0); if (n >= 2) "#${r.root}" else null }

    fun lipsync() {
        val c = ps.clip
        if (c == null) st.message = "اختار مقطع الصوت من الخط الزمني أولاً"
        else launch("دا يزامن الفم…") {
            val n = AudioMix.lipsyncMouths(ctx, st.project, c, who())
            st.message = "تزامن الفم: $n مفتاح"
        }
    }
    fun open(x: Sheet) { st.playing = false; sheet = x }
    fun undo() { st.run { st.project.undo() }; st.audioRev++ }
    fun redo() { st.run { st.project.redo() }; st.audioRev++ }
    fun blink() = st.rigOp("auto_blink", JSONObject().put("breathe", true).apply { who()?.let { put("who", it) } }) { o -> (o as JSONObject).let { "انضاف رمش ${it.getInt("blinks")}" } }
    fun copyMotion() = st.run {
        copied = st.project.query("motion_copy", JSONObject().apply { who()?.let { put("who", it) } }) as JSONObject
        st.message = "انتسخت حركة «${rig?.name}». اختار شخصية ثانية واضغط لصق"
    }
    fun pasteMotion(mirror: Boolean = false, amount: Double = 1.0) = st.rigOp("motion_paste", JSONObject().put("motion", copied).put("from", st.frame).put("mirror", mirror).put("amount", amount).apply { who()?.let { put("who", it) } }) { "انلصقت الحركة من الإطار ${st.frame + 1}" }
    fun record() { ps.recording = !ps.recording; if (ps.recording) st.message = "التسجيل جاهز: اسحب أي عصا والمشهد يشتغل ويسجّل حركتك" }
    fun export() { st.askExport = true; onClose() }
    fun fitStage() { if (stage.width > 0) st.fit(stage.width.toFloat(), stage.height.toFloat()) }
    fun extend() {
        val end = ps.clips.maxOfOrNull { it.start + ps.length(it, fps) }?.let { kotlin.math.ceil(it).toInt() } ?: 0
        if (end > st.project.summary.frames) { st.run { st.project.exec(cmd("set_doc", "frames" to end)) }; st.audioRev++ }
    }
    fun image() = pickImage.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    fun video() = pickVideo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.VideoOnly))
    fun anyFile() = pickFile.launch(arrayOf("image/*", "video/*", "audio/*"))

    val canUndo = st.project.summary.canUndo; val canRedo = st.project.summary.canRedo
    val menus: List<Pair<String, List<Item>>> = listOf(
        "ملف" to listOf(
            Item(Ic.Image, "استيراد صورة", ps.busy == null) { image() }, Item(Ic.Video, "استيراد فيديو", ps.busy == null) { video() },
            Item(Ic.Music, "استيراد صوت", ps.busy == null) { pickAudio.launch("audio/*") }, Item(Ic.Folder, "استيراد من الملفات", ps.busy == null) { anyFile() },
            Item(Ic.Export, "تصدير") { export() }, Item(Ic.Close, "خروج من القسم") { onClose() }),
        "تحرير" to listOf(
            Item(Ic.Undo, "تراجع", canUndo) { undo() }, Item(Ic.Redo, "إعادة", canRedo) { redo() },
            Item(Ic.Copy, "نسخ الحركة", rig != null) { copyMotion() }, Item(Ic.Paste, "لصق الحركة", copied != null && rig != null) { pasteMotion() },
            Item(Ic.Flip, "لصق معكوس", copied != null && rig != null) { pasteMotion(mirror = true) },
            Item(Ic.Plus, "لصق بحركة أكبر", copied != null && rig != null) { pasteMotion(amount = 1.4) },
            Item(Ic.Minus, "لصق بحركة أخف", copied != null && rig != null) { pasteMotion(amount = 0.6) }),
        "الشخصية" to listOf(
            Item(Ic.Plus, "إضافة شخصية") { open(Sheet.Add) }, Item(Ic.Character, "الوضعيات", rig != null) { sheet = Sheet.Poses },
            Item(Ic.Blink, "رمش وتنفّس") { blink() }, Item(Ic.Joystick, "عصا لكل العظام", rig != null) { rig?.let { r -> st.run { st.project.call("stick_all", obj("root" to r.root)) } } },
            Item(Ic.Trash, "احذف كل العصي") { st.run { st.project.call("stick_clear", JSONObject()) } },
            Item(Ic.Tree, "حالة العظام") { boneStatus = true; bones = true }, Item(Ic.Panel, "أدوات الاستوديو") { st.playing = false; tools = true }),
        "الصوت" to listOf(
            Item(Ic.Face, "مزامنة الفم") { lipsync() }, Item(Ic.Speak, "كلام مكتوب") { open(Sheet.Speak) }, Item(Ic.Chat, "حوار وترجمة") { open(Sheet.Talk) },
            Item(Ic.Clock, "مدّد المشهد للصوت", ps.clips.isNotEmpty()) { extend() }),
        "عرض" to listOf(
            Item(Ic.Bone, if (bones) "إخفاء العظام" else "إظهار العظام") { bones = !bones },
            Item(Ic.Bolt, if (ps.light) "معاينة كاملة" else "معاينة خفيفة") { ps.light = !ps.light },
            Item(Ic.Video, "الكاميرا") { open(Sheet.Camera) }, Item(Ic.Zoom, "ملاءمة المشهد") { fitStage() },
            Item(Ic.Plus, "تكبير الخط الزمني") { ps.pxFrame = (ps.pxFrame * 1.5f).coerceAtMost(32f) },
            Item(Ic.Minus, "تصغير الخط الزمني") { ps.pxFrame = (ps.pxFrame / 1.5f).coerceAtLeast(1f) }),
    )

    MaterialTheme(colorScheme = darkColorScheme(primary = ACCENT, surface = PANEL, background = NIGHT)) {
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr, LocalContentColor provides INK) {
            Column(Modifier.fillMaxSize().background(NIGHT).systemBarsPadding()) {
                // شريط القوائم، مثل برامج اللابتوب
                Row(Modifier.fillMaxWidth().height(30.dp).background(PANEL).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    IconBtn(Ic.Close, "إغلاق التحريك والإنتاج", onClick = onClose)
                    menus.forEach { (name, items) -> Menu(name, items) }
                    Text(st.project.summary.name, fontSize = 11.sp, color = DIM, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                    IconBtn(Ic.Undo, "تراجع", enabled = canUndo) { undo() }
                    IconBtn(Ic.Redo, "إعادة", enabled = canRedo) { redo() }
                    Line()
                    IconBtn(Ic.FlipStart, "للبداية") { st.playing = false; st.frame = 0 }
                    IconBtn(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل", selected = st.playing) { st.playing = !st.playing }
                    IconBtn(Ic.FlipEnd, "للنهاية") { st.playing = false; st.frame = st.project.summary.frames - 1 }
                    Text(timeText(st.frame.toFloat(), fps), fontSize = 13.sp, fontWeight = FontWeight.Bold, color = ACCENT, modifier = Modifier.padding(horizontal = 8.dp))
                }
                HLine()
                // شريط الأدوات: كل ميزة بأيقونتها
                Row(Modifier.fillMaxWidth().background(Pro.Bar2).horizontalScroll(rememberScrollState()).padding(horizontal = 4.dp).height(Pro.ToolH), verticalAlignment = Alignment.CenterVertically) {
                    val tw = 64.dp
                    ProTool(Ic.Plus, "إضافة شخصية", width = tw) { open(Sheet.Add) }
                    ProTool(Ic.Record, "تسجيل الحركة", selected = ps.recording, width = tw) { record() }
                    ProSep()
                    ProTool(Ic.Face, "مزامنة الفم", width = tw) { lipsync() }
                    ProTool(Ic.Speak, "كلام مكتوب", width = tw) { open(Sheet.Speak) }
                    ProTool(Ic.Chat, "حوار وترجمة", width = tw) { open(Sheet.Talk) }
                    ProSep()
                    ProTool(Ic.Blink, "رمش وتنفّس", width = tw, hint = "اختياري") { blink() }
                    ProTool(Ic.Character, "الوضعيات", enabled = rig != null, width = tw) { sheet = Sheet.Poses }
                    ProTool(Ic.Copy, "نسخ الحركة", enabled = rig != null, width = tw) { copyMotion() }
                    ProTool(Ic.Paste, "لصق الحركة", enabled = copied != null && rig != null, width = tw) { pasteMotion() }
                    ProSep()
                    ProTool(Ic.Video, "الكاميرا", width = tw, hint = "اختياري") { open(Sheet.Camera) }
                    ProTool(Ic.Bolt, "معاينة خفيفة", selected = ps.light, width = tw) { ps.light = !ps.light }
                    ProTool(Ic.Bone, "العظام", selected = bones, width = tw) { bones = !bones }
                    ProTool(Ic.Tree, "حالة العظام", selected = boneStatus, width = tw) { boneStatus = !boneStatus; if (boneStatus) { bones = true; touch = Touch.Bone } }
                    ProTool(Ic.Panel, "أدوات الاستوديو", selected = tools, width = tw) { st.playing = false; tools = true }
                    ProSep()
                    ProTool(Ic.Cursor, "ماوس متحرك", selected = VirtualMouse.on, width = tw) { VirtualMouse.toggle() }
                    ScreenshotButton(st, true)
                    ProTool(Ic.Export, "تصدير", width = tw) { export() }
                }
                HLine()
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    // صندوق الأدوات
                    Column(Modifier.width(36.dp).fillMaxHeight().background(PANEL).verticalScroll(rememberScrollState()).padding(vertical = 3.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Touch.values().forEach { t -> IconBtn(t.icon, t.label, selected = touch == t) { touch = t } }
                        Box(Modifier.padding(vertical = 3.dp).width(22.dp).height(1.dp).background(Pro.Line))
                        IconBtn(Ic.Joystick, "رتّب أماكن العصي", selected = ps.arrange) { ps.arrange = !ps.arrange; if (ps.arrange) st.message = "اسحب العصا للمكان الي تريده، وبعدين اطفي الترتيب" }
                        IconBtn(Ic.Zoom, "ملاءمة المشهد") { fitStage() }
                    }
                    VLine()
                    ImportPanel(st, ps, touch == Touch.Image, Modifier.width(148.dp).fillMaxHeight(),
                        onImage = ::image, onVideo = ::video, onAudio = { pickAudio.launch("audio/*") }, onFile = ::anyFile,
                        onPickImage = { ps.imageId = it; st.layerId = it; touch = Touch.Image })
                    VLine()
                    Box(Modifier.weight(1f).fillMaxHeight().background(Pro.Stage).clipToBounds()) {
                        val input = remember(st, touch) { if (touch == Touch.Bone) ctl else null }
                        Box(Modifier.fillMaxSize().onSizeChanged { if (it.width > 0) { stage = it; st.fit(it.width.toFloat(), it.height.toFloat()) } }) {
                            DocCanvas(st, input ?: NoInput, { st.view = it })
                        }
                        if (touch != Touch.Bone) MoveLayer(st, ps, touch)
                        // بالتسجيل العصي تبقى: الإصبع عليها والمشهد يشتغل
                        if (!playingLight || ps.recording) Sticks(st, ps)
                        (ps.busy ?: st.message)?.let { m ->
                            Text(m, fontSize = 11.sp, color = INK, modifier = Modifier.align(Alignment.BottomCenter).padding(6.dp)
                                .clip(RoundedCornerShape(3.dp)).background(Pro.Bar2).border(1.dp, Pro.Line, RoundedCornerShape(3.dp)).clickable { st.message = null }.padding(horizontal = 10.dp, vertical = 5.dp))
                        }
                    }
                    VLine()
                    if (boneStatus) BoneStatusPanel(st, ps.rig?.bones?.toSet(), Modifier.width(210.dp).fillMaxHeight()) { boneStatus = false }
                    else CharacterPanel(st, ps, Modifier.width(180.dp).fillMaxHeight(), onAdd = { open(Sheet.Add) })
                }
                HLine()
                ClipBar(st, ps, ::extend)
                HLine()
                Box(Modifier.fillMaxWidth().heightIn(min = 76.dp, max = 112.dp).verticalScroll(rememberScrollState())) {
                    ProductionTimeline(st, ps, Modifier.height((44 + 30 * maxOf(1, lanesOf(ps.clips).size)).dp).onSizeChanged { ps.width = it.width })
                }
            }
        }
    }
    if (tools) StudioTools(st) { tools = false; ps.reload(st) }
    when (sheet) {
        Sheet.Add -> AddCharacterDialog(st) { sheet = Sheet.None; ps.reload(st) }
        Sheet.Speak -> SpeakDialog(st) { sheet = Sheet.None }
        Sheet.Talk -> DirectorDialog(st, Stage.Talk) { sheet = Sheet.None }
        Sheet.Camera -> DirectorDialog(st, Stage.Camera) { sheet = Sheet.None }
        Sheet.Poses -> PosesDialog(st, ps) { sheet = Sheet.None }
        Sheet.None -> {}
    }
}

private class Item(val icon: Ic, val label: String, val enabled: Boolean = true, val run: () -> Unit)

@Composable
private fun HLine() = Box(Modifier.fillMaxWidth().height(1.dp).background(Pro.Line))
@Composable
private fun VLine() = Box(Modifier.fillMaxHeight().width(1.dp).background(Pro.Line))
@Composable
private fun Line() = Box(Modifier.padding(horizontal = 4.dp).width(1.dp).height(18.dp).background(Pro.Line))

@Composable
private fun Menu(name: String, items: List<Item>) {
    var open by remember { mutableStateOf(false) }
    Box {
        Text(name, fontSize = 12.sp, color = INK, modifier = Modifier.clip(RoundedCornerShape(3.dp)).background(if (open) Pro.Selected else Color.Transparent)
            .clickable { open = true }.padding(horizontal = 9.dp, vertical = 5.dp))
        DropdownMenu(open, { open = false }, containerColor = Pro.Bar2, shape = RoundedCornerShape(4.dp)) {
            items.forEach { i ->
                Row(Modifier.width(190.dp).clickable(enabled = i.enabled) { open = false; i.run() }.padding(horizontal = 12.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(i.label, fontSize = 12.sp, color = if (i.enabled) INK else DIM.copy(alpha = 0.5f), textAlign = TextAlign.End, modifier = Modifier.weight(1f))
                    Spacer(Modifier.width(10.dp))
                    Icon(i.icon, if (i.enabled) INK else DIM.copy(alpha = 0.5f), 15.dp)
                }
            }
        }
    }
}

/** زر أيقونة صغير؛ الضغط المطوّل يطلع اسمه. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun IconBtn(icon: Ic, label: String, selected: Boolean = false, enabled: Boolean = true, tint: Color? = null, onClick: () -> Unit) {
    var tip by remember { mutableStateOf(false) }
    Box {
        Box(Modifier.padding(horizontal = 1.dp).size(width = 30.dp, height = 28.dp).clip(RoundedCornerShape(3.dp)).background(if (selected) Pro.Selected else Color.Transparent)
            .combinedClickable(enabled = enabled, onLongClick = { tip = true }, onClick = onClick)
            .semantics { contentDescription = tr(label) }, contentAlignment = Alignment.Center) {
            Icon(icon, (tint ?: if (selected) Color.White else INK).copy(alpha = if (enabled) 1f else 0.35f), 16.dp)
            if (selected) Box(Modifier.align(Alignment.BottomCenter).width(16.dp).height(2.dp).background(ACCENT))
        }
        if (tip) androidx.compose.ui.window.Popup(alignment = Alignment.TopCenter, offset = IntOffset(0, -70), onDismissRequest = { tip = false }) {
            Text(label, fontSize = 11.sp, color = Color.White, modifier = Modifier.clip(RoundedCornerShape(3.dp)).background(Color(0xFF111214)).padding(horizontal = 8.dp, vertical = 5.dp))
        }
    }
}

/** رأس لوحة: اسمها وأيقونتها. */
@Composable
private fun Head(label: String, icon: Ic) = Row(Modifier.fillMaxWidth().height(24.dp).background(Pro.Bar2).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
    Text(label, fontSize = 11.sp, fontWeight = FontWeight.Bold, color = INK, textAlign = TextAlign.End, maxLines = 1, modifier = Modifier.weight(1f))
    Spacer(Modifier.width(6.dp))
    Icon(icon, DIM, 13.dp)
}

/** سطر أمر داخل لوحة: النص وأيقونته على يمينه. */
@Composable
private fun Cmd(icon: Ic, label: String, enabled: Boolean = true, selected: Boolean = false, onClick: () -> Unit) =
    Row(Modifier.fillMaxWidth().height(28.dp).clip(RoundedCornerShape(3.dp)).background(if (selected) Pro.Selected else Color.Transparent)
        .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        val c = if (enabled) INK else DIM.copy(alpha = 0.45f)
        Text(label, fontSize = 11.sp, color = c, textAlign = TextAlign.End, maxLines = 1, modifier = Modifier.weight(1f))
        Spacer(Modifier.width(8.dp))
        Icon(icon, c, 14.dp)
    }

/** اللوحة اليسرى: الاستيراد من المعرض والملفات، والصور المستوردة وحجمها. */
@Composable
private fun ImportPanel(st: WorkState, ps: ProductionState, moving: Boolean, modifier: Modifier, onImage: () -> Unit, onVideo: () -> Unit,
                        onAudio: () -> Unit, onFile: () -> Unit, onPickImage: (Long) -> Unit) {
    val all = remember(st.tick) { runCatching { (st.project.query("image_info", JSONObject()) as JSONArray).let { a -> List(a.length()) { a.getJSONObject(it) } } }.getOrDefault(emptyList()) }
    // أجزاء الشخصيات المرسومة صور مو «صور مستوردة»
    val parts = ps.rigs.flatMap { it.layers }.toHashSet()
    val images = all.filterNot { it.getLong("id") in parts }
    val (recording, mic) = rememberVoiceRecorder(st)
    Column(modifier.background(PANEL)) {
        Head("الاستيراد", Ic.Folder)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(4.dp)) {
            Cmd(Ic.Image, "صورة من المعرض", ps.busy == null, onClick = onImage)
            Cmd(Ic.Video, "فيديو من المعرض", ps.busy == null, onClick = onVideo)
            Cmd(Ic.Music, "صوت", ps.busy == null, onClick = onAudio)
            Cmd(Ic.Folder, "من الملفات", ps.busy == null, onClick = onFile)
            Cmd(if (recording) Ic.Stop else Ic.Mic, if (recording) "إيقاف التسجيل" else "سجّل صوت", selected = recording, onClick = mic)
            if (images.isNotEmpty()) { Spacer(Modifier.height(4.dp)); Head("عناصر المشهد", Ic.Layers) }
            images.forEach { o ->
                val id = o.getLong("id")
                Cmd(if (o.getInt("regions") > 1) Ic.Video else Ic.Image, o.getString("name"), selected = moving && ps.imageId == id) { onPickImage(id) }
            }
            val sel = images.firstOrNull { it.getLong("id") == ps.imageId }
            if (sel != null) {
                val id = sel.getLong("id"); val now = sel.getDouble("scale").toFloat()
                var k by remember(id, now) { mutableFloatStateOf(1f) }
                Text("حجم الصورة ${(now * k * 100).roundToInt()}٪", fontSize = 10.sp, color = DIM, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth())
                Slider(k, { k = it }, valueRange = 0.1f..3f, onValueChangeFinished = { st.run { st.project.call("image_place", obj("layer" to id, "scale" to now * k)) } },
                    modifier = Modifier.height(30.dp).semantics { contentDescription = tr("حجم الصورة") })
                Cmd(Ic.Front, "قدّام") { st.run { st.project.call("image_place", obj("layer" to id, "front" to true)) } }
                Cmd(Ic.Behind, "ورا") { st.run { st.project.call("image_place", obj("layer" to id, "front" to false)) } }
                Cmd(Ic.Trash, "حذف الصورة") { st.run { st.project.exec(cmd("remove_layer", "id" to id)) }; ps.imageId = null }
            }
        }
    }
}

/** اللوحة اليمنى: الشخصيات بأسمائها، وتحتها تبويبات: التحكم، الخصائص، العظام. */
@Composable
private fun CharacterPanel(st: WorkState, ps: ProductionState, modifier: Modifier, onAdd: () -> Unit) {
    var rename by remember { mutableStateOf<Rig?>(null) }
    var tab by remember { mutableIntStateOf(0) }
    Column(modifier.background(PANEL)) {
        Head("الشخصيات", Ic.Character)
        Column(Modifier.heightIn(max = 96.dp).verticalScroll(rememberScrollState()).padding(horizontal = 4.dp, vertical = 2.dp)) {
            ps.rigs.forEach { r -> Cmd(Ic.Rig, r.name, selected = r.root == ps.rigRoot) { ps.rigRoot = r.root; st.selBone = null; st.redraw() } }
            if (ps.rigs.isEmpty()) Text("ماكو شخصية بعظام. أضف شخصية من مشاريعك.", fontSize = 10.sp, color = DIM, modifier = Modifier.padding(6.dp))
            Cmd(Ic.Plus, "إضافة من مشاريعي", onClick = onAdd)
        }
        HLine()
        val r = ps.rig ?: return@Column
        Row(Modifier.fillMaxWidth().height(26.dp).background(Pro.Bar2)) {
            listOf("التحكم", "الخصائص", "العظام").forEachIndexed { i, name ->
                Box(Modifier.weight(1f).fillMaxHeight().background(if (tab == i) PANEL else Color.Transparent).clickable { tab = i }, contentAlignment = Alignment.Center) {
                    Text(name, fontSize = 11.sp, color = if (tab == i) INK else DIM, fontWeight = if (tab == i) FontWeight.Bold else FontWeight.Normal)
                    if (tab == i) Box(Modifier.align(Alignment.TopCenter).fillMaxWidth().height(2.dp).background(ACCENT))
                }
            }
        }
        fun op(method: String, args: JSONObject, msg: String? = null) { st.run { st.project.call(method, args.put("root", r.root)) }; msg?.let { st.message = it }; ps.reload(st) }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(4.dp)) {
            if (tab == 0) {
                val bone = st.selBone?.takeIf { it in r.bones }
                Cmd(Ic.Joystick, "عصا للعظمة المختارة", bone != null) { st.run { st.project.call("stick_add", obj("bone" to bone, "x" to 0.85, "y" to 0.5)) } }
                Cmd(Ic.Move, "عصا نقل للعظمة", bone != null) { st.run { st.project.call("stick_add", obj("bone" to bone, "move" to true, "x" to 0.15, "y" to 0.5)) } }
                Cmd(Ic.Nodes, "عصا لكل العظام") { op("stick_all", JSONObject()) }
                Cmd(Ic.Trash, "احذف كل العصي") { st.run { st.project.call("stick_clear", JSONObject()) } }
            }
            if (tab == 1) {
                var k by remember(r.root, st.tick) { mutableFloatStateOf(1f) }
                Text("الحجم ${(k * 100).roundToInt()}٪", fontSize = 10.sp, color = DIM, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth())
                Slider(k, { k = it }, valueRange = 0.25f..2.5f, onValueChangeFinished = { op("rig_transform", JSONObject().put("scale", k.toDouble())) },
                    modifier = Modifier.height(30.dp).semantics { contentDescription = tr("حجم الشخصية") })
                Cmd(Ic.Front, "قدّام") { op("rig_order", JSONObject().put("front", true)) }
                Cmd(Ic.Behind, "ورا") { op("rig_order", JSONObject().put("front", false)) }
                Cmd(Ic.Pen, "تغيير الاسم") { rename = r }
                Cmd(if (r.locked) Ic.Lock else Ic.Unlock, if (r.locked) "افتح القفل" else "اقفلها", selected = r.locked) { op("rig_set", JSONObject().put("locked", !r.locked)) }
                Cmd(if (r.hidden) Ic.EyeOff else Ic.Eye, if (r.hidden) "أظهرها" else "أخفيها", selected = r.hidden) { op("rig_set", JSONObject().put("visible", r.hidden)) }
            }
            if (tab == 2) {
                val names = remember(st.tick, r.root) { boneNames(st) }
                r.bones.forEach { b -> Cmd(Ic.Bone, ArNames.ar(names[b] ?: "عظمة $b"), selected = b == st.selBone) { st.selBone = b; st.redraw() } }
            }
        }
    }
    rename?.let { r ->
        var name by remember(r.root) { mutableStateOf(r.name) }
        AlertDialog(onDismissRequest = { rename = null }, title = { Text("اسم الشخصية") }, text = { OutlinedTextField(name, { name = it }, singleLine = true) },
            confirmButton = { TextButton({ st.run { st.project.call("rig_rename", obj("root" to r.root, "name" to name)) }; ps.reload(st); rename = null }) { Text("حفظ") } },
            dismissButton = { TextButton({ rename = null }) { Text("إلغاء") } })
    }
}

private fun boneNames(st: WorkState): Map<Long, String> = st.project.summary.bones.associate { it.id to it.name }

/** سحب لنقل الشخصية أو الصورة: يتطبق من ترفع إصبعك، والخط يبين المسافة. */
@Composable
private fun MoveLayer(st: WorkState, ps: ProductionState, touch: Touch) {
    var from by remember { mutableStateOf<Offset?>(null) }
    var to by remember { mutableStateOf(Offset.Zero) }
    Canvas(Modifier.fillMaxSize().semantics { contentDescription = tr(touch.label) }.pointerInput(touch) {
        awaitEachGesture {
            val down = awaitFirstDown()
            from = down.position; to = down.position
            while (true) {
                val ev = awaitPointerEvent()
                val c = ev.changes.firstOrNull { it.id == down.id } ?: break
                if (!c.pressed) break
                to = c.position; c.consume()
            }
            val a = from; from = null
            if (a != null && (to - a).getDistance() > 6f) {
                val (ax, ay) = st.view.toDoc(a.x, a.y); val (bx, by) = st.view.toDoc(to.x, to.y)
                if (touch == Touch.Character) {
                    val r = ps.rig
                    if (r == null) st.message = "اختار شخصية من اليمين"
                    else {
                        val p = st.toScene(ax, ay); val q = st.toScene(bx, by)
                        val args = obj("root" to r.root, "dx" to q.first - p.first, "dy" to q.second - p.second)
                        if (ps.recording) args.put("frame", st.frame)
                        st.run { st.project.call("rig_transform", args) }
                    }
                } else {
                    val id = ps.imageId
                    val o = runCatching { (st.project.query("image_info", JSONObject()) as JSONArray).let { x -> (0 until x.length()).map { x.getJSONObject(it) }.firstOrNull { it.getLong("id") == id } } }.getOrNull()
                    if (o == null) st.message = "اختار صورة من اليسار"
                    else st.run { st.project.call("image_place", obj("layer" to id, "x" to o.getDouble("x") + (bx - ax), "y" to o.getDouble("y") + (by - ay))) }
                }
            }
        }
    }) {
        from?.let { a -> drawLine(ACCENT, a, to, 3f); drawCircle(ACCENT, 10f, a); drawCircle(Color.White, 14f, to) }
    }
}

/**
 * عصي التحكم فوق المشهد: الدائرة تتسحب، وتحتها «حذف». بوضع الترتيب السحب ينقل مكانها.
 * بالتسجيل: أول ما تسحب يشتغل المشهد وتنحفظ حركتك إطار بإطار بأمر تراجع واحد.
 */
@Composable
private fun BoxScope.Sticks(st: WorkState, ps: ProductionState) {
    var area by remember { mutableStateOf(androidx.compose.ui.unit.IntSize.Zero) }
    val dens = LocalDensity.current
    val all = remember(st.tick, st.frame) { st.cachedControllers().filter { it.kind.startsWith("stick") && it.visible } }
    var binds by remember { mutableStateOf(mapOf<Long, Long>()) }
    binds = remember(st.tick) {
        all.associate { c -> c.id to runCatching { (st.project.query("controller_detail", obj("id" to c.id)) as JSONObject).getJSONArray("bindings").getJSONObject(0).getJSONObject("target").getLong("id") }.getOrDefault(0L) }
    }
    val mine = ps.rig?.bones?.toHashSet()
    val hidden = remember(st.tick) {
        runCatching { (st.project.query("bone_status", JSONObject()) as org.json.JSONArray).let { a -> (0 until a.length()).map { a.getJSONObject(it) }.filter { it.getBoolean("hidden") }.map { it.getLong("id") }.toHashSet() } }.getOrDefault(HashSet<Long>())
    }
    Box(Modifier.matchParentSize().onSizeChanged { area = it }) {
        if (area.width == 0) return@Box
        all.filter { (mine == null || binds[it.id] in mine) && binds[it.id] !in hidden }.forEach { c -> key(c.id) { Stick(st, ps, c, area) } }
    }
}

@Composable
private fun Stick(st: WorkState, ps: ProductionState, c: Ctl, area: androidx.compose.ui.unit.IntSize) {
    val dens = LocalDensity.current
    val r = with(dens) { c.radius.dp.toPx() }
    var knob by remember { mutableStateOf<Offset?>(null) }
    var place by remember(c.ux, c.uy) { mutableStateOf(Offset(c.ux * area.width, c.uy * area.height)) }
    val move = c.kind == "stick_move"
    // عينات التسجيل الجاري: إطار ← قيمة. تنضاف مع كل إطار حتى لو الإصبع ثابتة
    val samples = remember { LinkedHashMap<Int, Offset>() }
    var recording by remember { mutableStateOf(false) }
    LaunchedEffect(recording) { if (recording) snapshotFlow { st.frame }.collect { f -> knob?.let { if (st.playing) samples[f] = it } } }
    Column(Modifier.offset { IntOffset((place.x - r).roundToInt(), (place.y - r).roundToInt()) }.width((c.radius * 2).dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Canvas(Modifier.size((c.radius * 2).dp).semantics { contentDescription = tr("عصا ${c.name}") }.pointerInput(c.id, ps.arrange, ps.recording) {
            awaitEachGesture {
                val down = awaitFirstDown()
                down.consume()
                val center = Offset(size.width / 2f, size.height / 2f)
                fun value(p: Offset): Offset {
                    val v = (p - center) / (size.width / 2f)
                    val d = v.getDistance()
                    return if (d > 1f) v / d else v
                }
                val record = ps.recording && !ps.arrange
                val start = st.frame
                if (record) { samples.clear(); recording = true; st.playing = true }
                var last = down.position
                while (true) {
                    val ev = awaitPointerEvent()
                    val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                    if (!ch.pressed) break
                    ch.consume()
                    if (ps.arrange) {
                        place = Offset((place.x + ch.position.x - down.position.x).coerceIn(r, area.width - r), (place.y + ch.position.y - down.position.y).coerceIn(r, area.height - r))
                        continue
                    }
                    last = ch.position
                    val v = value(last)
                    knob = v
                    st.dragController(c.id, v)
                    // المشهد دار من البداية: نوقف التسجيل عند النهاية
                    if (record && st.frame < start) break
                    if (record) samples[st.frame] = v
                }
                if (ps.arrange) st.moveController(c.id, place.x / area.width, place.y / area.height)
                else {
                    val v = knob
                    if (record) {
                        recording = false; st.playing = false
                        if (samples.isNotEmpty()) {
                            val rows = JSONArray(samples.map { (f, k) -> JSONArray(listOf(f, k.x.toDouble(), k.y.toDouble())) })
                            st.run { st.project.call("record_stick", obj("id" to c.id, "samples" to rows)) }
                            st.message = "تسجلت حركة «${ArNames.ar(c.name)}»: ${samples.size} إطار"
                        }
                    } else if (v != null) st.releaseController(c.id, v)
                }
                knob = null
            }
        }) {
            val center = Offset(size.width / 2, size.height / 2)
            val color = if (move) Color(0xFFE5A33D) else ACCENT
            drawCircle(Color(0xB3141824), size.width / 2, center)
            drawCircle(color, size.width / 2 - 2f, center, style = androidx.compose.ui.graphics.drawscope.Stroke(3f))
            val v = knob ?: Offset(c.x, c.y)
            val dot = center + Offset(v.x, v.y) * (size.width * 0.34f)
            drawLine(color.copy(alpha = 0.6f), center, dot, 3f)
            drawCircle(if (c.keyed) Color(0xFFFFC93C) else Color.White, size.width * 0.16f, dot)
        }
        Text(ArNames.ar(c.name), fontSize = 8.sp, color = Color.White, maxLines = 1, modifier = Modifier.clip(RoundedCornerShape(4.dp)).background(Color(0xB3141824)).padding(horizontal = 3.dp))
        Text("حذف", fontSize = 10.sp, color = Color(0xFFFF6B6B), modifier = Modifier.clip(RoundedCornerShape(6.dp)).background(Color(0xD9141824))
            .clickable { st.run { st.project.call("controller_remove", obj("id" to c.id)) } }.padding(horizontal = 8.dp, vertical = 2.dp))
    }
}

/** رأس لوحة الخط الزمني: أدوات المقطع المختار وتكبير الخط. */
@Composable
private fun ClipBar(st: WorkState, ps: ProductionState, onExtend: () -> Unit) {
    val fps = st.project.summary.fps.coerceAtLeast(1)
    val c = ps.clip
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    Row(Modifier.fillMaxWidth().height(30.dp).background(Pro.Bar2).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("الخط الزمني", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = INK)
        Spacer(Modifier.width(8.dp))
        Text("إطار ${st.frame + 1}", fontSize = 11.sp, color = DIM)
        Text(" / ${timeText(st.project.summary.frames.toFloat(), fps)}", fontSize = 11.sp, color = DIM)
        Line()
        IconBtn(Ic.Minus, "تصغير الخط الزمني") { ps.pxFrame = (ps.pxFrame / 1.5f).coerceAtLeast(1f) }
        IconBtn(Ic.Plus, "تكبير الخط الزمني") { ps.pxFrame = (ps.pxFrame * 1.5f).coerceAtMost(32f) }
        val end = ps.clips.maxOfOrNull { it.start + ps.length(it, fps) }?.let { kotlin.math.ceil(it).toInt() } ?: 0
        if (end > st.project.summary.frames) IconBtn(Ic.Clock, "مدّد المشهد للصوت", tint = ACCENT, onClick = onExtend)
        Line()
        if (c == null) { if (ps.clips.isNotEmpty()) Text("اضغط على مقطع صوت حتى تعدّله", fontSize = 11.sp, color = DIM); return@Row }
        val file = ps.seconds(c.asset)
        fun edit(list: List<com.risha.studio.export.AudioClip>) = ps.setClips(st, list)
        fun change(f: (com.risha.studio.export.AudioClip) -> com.risha.studio.export.AudioClip) = edit(ps.clips.map { if (it.id == c.id) f(it) else it })
        IconBtn(Ic.Scissors, "قسّم") { edit(AudioEdit.split(ps.clips, c.id, st.frame.toFloat(), fps, file)) }
        IconBtn(Ic.TrimL, "قص البداية") { edit(AudioEdit.trimStart(ps.clips, c.id, st.frame.toFloat(), fps, file)) }
        IconBtn(Ic.TrimR, "قص النهاية") { edit(AudioEdit.trimEnd(ps.clips, c.id, st.frame.toFloat(), fps, file)) }
        IconBtn(Ic.Copy, "كرّر") { edit(AudioEdit.duplicate(ps.clips, c.id, fps, file)) }
        IconBtn(Ic.Trash, "احذف المقطع") { edit(ps.clips.filter { it.id != c.id }) }
        IconBtn(Ic.Ripple, "احذف وقرّب") { edit(AudioEdit.rippleDelete(ps.clips, c.id, fps, file)) }
        Line()
        IconBtn(Ic.VolDown, "نزّل الصوت") { change { it.copy(volume = (it.volume - 0.25f).coerceAtLeast(0f)) } }
        Text("${(c.volume * 100).roundToInt()}٪", fontSize = 10.sp, color = INK)
        IconBtn(Ic.VolUp, "علّي الصوت") { change { it.copy(volume = (it.volume + 0.25f).coerceAtMost(2f)) } }
        IconBtn(Ic.Mute, "كتم", selected = c.muted) { change { it.copy(muted = !it.muted) } }
        IconBtn(Ic.FadeIn, "تلاشي دخول", selected = c.fadeIn > 0f) { change { it.copy(fadeIn = if (it.fadeIn > 0f) 0f else 1f) } }
        IconBtn(Ic.FadeOut, "تلاشي خروج", selected = c.fadeOut > 0f) { change { it.copy(fadeOut = if (it.fadeOut > 0f) 0f else 1f) } }
        IconBtn(Ic.Speed, "السرعة") {
            val steps = listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f, 2f)
            change { it.copy(speed = steps[(steps.indexOf(it.speed) + 1) % steps.size]) }
        }
        Text("${c.speed}×", fontSize = 10.sp, color = INK)
        IconBtn(Ic.Wand, "نظّف الضوضاء") {
            scope.launch {
                ps.busy = "دا ينظف الصوت…"
                runCatching { AudioMix.denoise(ctx, st.project, c) }.onFailure { st.message = it.message }
                ps.busy = null; st.audioRev++
            }
        }
        Line()
        @Composable fun tag(label: String, on: Boolean, click: () -> Unit) = Text(label, fontSize = 10.sp, maxLines = 1, color = if (on) Color.White else DIM,
            modifier = Modifier.padding(horizontal = 2.dp).clip(RoundedCornerShape(3.dp)).background(if (on) Pro.Selected else Color.Transparent).clickable(onClick = click).padding(horizontal = 7.dp, vertical = 4.dp))
        listOf("voice" to "كلام", "music" to "موسيقى", "sfx" to "مؤثر").forEach { (id, label) -> tag(label, c.role.ifBlank { "voice" } == id) { change { it.copy(role = id) } } }
        ps.rig?.let { r -> tag("صوت «${r.name}»", c.owner == r.name) { change { it.copy(owner = if (it.owner == r.name) "" else r.name) } } }
    }
}

/** مكتبة الوضعيات للشخصية المختارة. */
@Composable
private fun PosesDialog(st: WorkState, ps: ProductionState, onDismiss: () -> Unit) {
    var name by remember { mutableStateOf("") }
    var rev by remember { mutableIntStateOf(0) }
    val items = remember(rev, st.tick) { runCatching { (st.project.query("library", obj("kind" to "pose")) as JSONArray).let { a -> List(a.length()) { a.getJSONObject(it).getString("name") } } }.getOrDefault(emptyList()) }
    AlertDialog(onDismissRequest = onDismiss, confirmButton = { TextButton(onDismiss) { Text("تم") } },
        title = { Text("وضعيات «${ps.rig?.name.orEmpty()}»") },
        text = {
            Column(Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState())) {
                OutlinedTextField(name, { name = it }, singleLine = true, placeholder = { Text("اسم الوضعية") })
                Button({
                    st.run { st.project.call("save_pose", obj("frame" to st.frame, "name" to name.ifBlank { "وضعية ${items.size + 1}" }, "bones" to JSONArray(ps.rig?.bones ?: emptyList<Long>()))) }
                    name = ""; rev++
                }) { Text("احفظ الوضعية الحالية") }
                items.forEachIndexed { i, n ->
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text(n, Modifier.weight(1f))
                        TextButton({ st.run { st.project.call("apply_pose", obj("index" to i, "frame" to st.frame)) }; onDismiss() }) { Text("طبّق") }
                        TextButton({ st.run { st.project.call("delete_library_item", obj("kind" to "pose", "index" to i)) }; rev++ }) { Text("حذف") }
                    }
                }
            }
        })
}
