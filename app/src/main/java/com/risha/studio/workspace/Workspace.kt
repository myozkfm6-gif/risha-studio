package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.drawText
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.risha.studio.engine.Project
import com.risha.studio.export.Exporter
import com.risha.studio.export.Format
import com.risha.studio.home.MenuRow
import com.risha.studio.home.ProjectStore
import com.risha.studio.home.shareFile
import com.risha.studio.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** ساعة التشغيل. مسجّل الدروس يبدلها بساعة الفيديو حتى كل إطار ينتصور بوقته. */
object PlayClock { @Volatile var now: () -> Long = System::nanoTime }

@Composable
fun WorkspaceScreen(project: Project, store: ProjectStore, initialMode: Mode = Mode.Draw, initialPanel: String? = null, onClose: () -> Unit) {
    val st = remember(project) { WorkState(project).also { it.mode = initialMode } }
    val ctl = remember(st) { ToolController(st) }
    val lesson = remember(st) { Lesson.take(st) }
    val scope = rememberCoroutineScope()
    val ctx = LocalContext.current
    var panel by remember { mutableStateOf(initialPanel) }   // layers | color | settings
    var exportOpen by remember { mutableStateOf(false) }
    var replaceAsk by remember { mutableStateOf(false) }
    var info by remember { mutableStateOf<String?>(null) }
    var presetOpen by remember { mutableStateOf(false) }
    val number = remember(project.file) { store.numberOf(project.file) }
    var saving by remember { mutableStateOf(false) }
    val s = project.summary

    fun save(then: (() -> Unit)? = null) = scope.launch {
        saving = true
        val r = withContext(Dispatchers.IO) { runCatching { project.save(); store.writeThumb(project) } }
        saving = false
        r.onSuccess { com.risha.studio.home.Drafts.clear(project.file) }
        r.onFailure { st.message = "فشل الحفظ: ${it.message}" }.onSuccess { then?.invoke() }
    }

    // حفظ تلقائي عند مغادرة التطبيق
    val owner = LocalLifecycleOwner.current
    DisposableEffect(owner) {
        val o = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_PAUSE && com.risha.studio.info.Prefs.autosave(ctx) && project.isOpen && project.summary.dirty)
            // بخيط ثاني: حفظ ملف ثقيل على خيط الشاشة يطلّع «التطبيق لا يستجيب»
            kotlin.concurrent.thread(name = "risha-autosave") { runCatching { project.save(); com.risha.studio.home.Drafts.clear(project.file); store.writeThumb(project) } } }
        owner.lifecycle.addObserver(o)
        onDispose { owner.lifecycle.removeObserver(o) }
    }
    // مسودة استرجاع بخيط ثاني: إذا الجهاز طفى أو أندرويد سد التطبيق، الشغل يرجع
    LaunchedEffect(project) {
        var last = project.revision
        while (true) {
            delay(com.risha.studio.home.Drafts.EVERY)
            val f = project.file ?: continue
            if (!project.isOpen || !project.summary.dirty || project.revision == last || st.playing || saving) continue
            last = project.revision
            withContext(Dispatchers.IO) { runCatching { project.draft(com.risha.studio.home.Drafts.of(f)) } }
            if (!project.summary.dirty) com.risha.studio.home.Drafts.clear(f)
        }
    }
    // التشغيل الحقيقي بمعدل إطارات المشروع
    val audioPreview = remember(project) { com.risha.studio.export.AudioMix.Preview(ctx, project) }
    DisposableEffect(st) { onDispose { st.scene.close() } }
    DisposableEffect(audioPreview) { onDispose { audioPreview.stop() } }
    LaunchedEffect(st.playing) {
        if (st.playing) { withContext(Dispatchers.Default) { audioPreview.prepare() }; if (!st.playing) return@LaunchedEffect; audioPreview.play(st.frame.toFloat()) } else audioPreview.stop()
        var last = st.frame
        // الوقت الحقيقي هو الي يحدد الإطار: إذا الجهاز تأخر يقفز إطار وما تصير الحركة بطيئة ولا تطلع برا الصوت
        val f0 = st.frame; val t0 = PlayClock.now()
        while (st.playing) {
            val fps = project.summary.fps.coerceAtLeast(1)
            val step = ((PlayClock.now() - t0) / 1e9 * fps).toLong()
            delay((((step + 1) * 1000.0 / fps) - (PlayClock.now() - t0) / 1e6).toLong().coerceAtLeast(1))
            if (!st.playing) break
            val range = st.playRange
            if (range != null) {
                val len = (range[1] - range[0] + 1).coerceAtLeast(1)
                st.frame = (range[0] + step % len).toInt().coerceIn(0, (project.summary.frames - 1).coerceAtLeast(0))
                last = st.frame
                continue
            }
            val heard = audioPreview.seconds()?.takeIf { it < (project.summary.frames - 0.5f) / fps }
            st.frame = if (heard != null) (heard * fps + 0.05f).toInt() else ((f0 + ((PlayClock.now() - t0) / 1e9 * fps + 0.05).toLong()) % project.summary.frames.coerceAtLeast(1)).toInt()
            if (st.frame < last) runCatching { audioPreview.play(0f) } // رجع للبداية: الصوت يرجع وياه
            last = st.frame
        }
    }
    LaunchedEffect(st.playing) { if (!st.playing) st.playRange = null }
    DisposableEffect(st) { com.risha.studio.workspace.Shortcuts.load(ctx); Shortcuts.target = st; onDispose { if (Shortcuts.target === st) Shortcuts.target = null } }
    LaunchedEffect(project) { st.penGamma = project.summary.meta["pen_gamma"]?.toFloatOrNull()?.coerceIn(0.3f, 3f) ?: 1f }
    LaunchedEffect(st.mode) { if (st.mode != Mode.Draw) st.clearSelection() }
    LaunchedEffect(st.tool) { if (st.tool != Tool.Select) st.clearSelection() }

    PadLink(st)
    LaunchedEffect(st.askPanel) { st.askPanel?.let { panel = it; st.askPanel = null } }
    LaunchedEffect(st.mode, st.tool) { if (st.lab != Lab.Swing) st.lab = null }
    // النقل الحي ياخذ مكان اللوحة (نفس المشروع ونفس أدوات العظام)، فما ينرسم المشهد مرتين
    LaunchedEffect(st.askExport) { if (st.askExport) { exportOpen = true; st.askExport = false } }
    if (st.production) com.risha.studio.production.ProductionScreen(st, ctl) { st.production = false; st.viewInit = false }
    else if (st.studioTools) StudioTools(st) { st.studioTools = false; st.viewInit = false }
    else if (st.liveStage) com.risha.studio.live.LiveStageScreen(st, ctl) { st.liveStage = false }
    else if (st.freeMotion) FreeMotionScreen(st) { st.freeMotion = false; st.playing = false; st.viewInit = false }
    else if (st.clean) {
        CleanScreen(st)
        Box(Modifier.fillMaxSize().background(if (st.cleanBg != 0) Color(st.cleanBg) else Color(s.background)).onSizeChanged { if (it.width > 0) st.fit(it.width.toFloat(), it.height.toFloat()) }
            .pointerInput(Unit) { detectTapGestures(onDoubleTap = { st.clean = false; st.viewInit = false }) }) {
            Box(Modifier.fillMaxSize().clipToBounds()) { DocCanvas(st, NoInput, { }) }
            Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onDoubleTap = { st.clean = false; st.viewInit = false }) })
        }
    }
    else BoxWithConstraints(Modifier.fillMaxSize()) {
    val wide = maxWidth > maxHeight
    // «أفقي»: وضع طولي مثل برامج التحريك (أشرطة فوق، أدوات يسار، لوحات يمين، خط زمني جوه)
    val tall = !wide && com.risha.studio.ui.Orient.portrait(ctx)
    val pro = wide || tall
    var tallProps by remember { mutableStateOf(false) }
    // بالعرضي: كثافة مضغوطة مثل OpenBone (أشرطة رفيعة وأزرار صغيرة) مهما كان حجم الخط بالجهاز
    val baseDensity = androidx.compose.ui.platform.LocalDensity.current
    val k = if (wide) (maxHeight.value / 600f).coerceIn(0.6f, 1f) else if (tall) 0.85f else 1f
    androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides
        androidx.compose.ui.unit.Density(baseDensity.density * k, if (pro) 1f else baseDensity.fontScale)) {
    Column(Modifier.fillMaxSize().background(if (pro) Ws.Bg else Brand.Cream).systemBarsPadding()) {
        if (pro) WideBars(st, saving, number, onBack = { save { onClose() } }, onSave = { save() }, onExport = { exportOpen = true },
            panel = panel, setPanel = { panel = it }, onInfo = { info = it }, onPresets = { presetOpen = true }, onBuild = { st.autoBuild(false) { replaceAsk = true } })
        // ───── الشريط العلوي ─────
        if (!pro) Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            ToolButton(Ic.Back, "رجوع") { save { onClose() } }
            ToolButton(Ic.Turn, com.risha.studio.ui.Orient.label(ctx)) { com.risha.studio.ui.Orient.toggle(ctx) }
            com.risha.studio.ui.BlinkingR(30.dp)
            Column(Modifier.weight(1f).padding(horizontal = 6.dp)) {
                Text(s.name, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(if (saving) "جارٍ الحفظ…" else if (s.dirty) "تغييرات غير محفوظة" else "محفوظ ✓", fontSize = 11.sp, color = Brand.Muted)
            }
            ToolButton(Ic.Undo, "تراجع", enabled = s.canUndo) { st.run { project.undo() }; st.refreshBox() }
            ToolButton(Ic.Redo, "إعادة", enabled = s.canRedo) { st.run { project.redo() }; st.refreshBox() }
            ScreenshotButton(st)
            ToolButton(Ic.Save, "حفظ") { save() }
            ToolButton(Ic.Download, "تصدير") { exportOpen = true }
        }
        if (!pro) ModeBar(st)
        // ───── اللوحة ─────
        // بوضع «أفقي» الترتيب يسار ← يمين ثابت: الأدوات يسار واللوحات يمين مثل الصورة
        androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides
            if (tall) androidx.compose.ui.unit.LayoutDirection.Ltr else androidx.compose.ui.platform.LocalLayoutDirection.current) {
        Row(Modifier.weight(1f).fillMaxWidth()) {
        if (tall) ProLeftColumn(st)
        Box(Modifier.weight(1f).fillMaxHeight().clipToBounds().background(if (pro) Ws.Stage else if (Brand.dark) Brand.Cream else Color(0xFFEDE3DA)).semantics { contentDescription = com.risha.studio.ui.tr("لوحة الرسم") }.onSizeChanged {
            if (!st.viewInit && it.width > 0) { st.fit(it.width.toFloat(), it.height.toFloat()); st.viewInit = true }
        }) {
            DocCanvas(st, ctl, { st.view = it })
            if (st.mode != Mode.Draw) JoystickOverlay(st)
            if (st.pieOn && st.mode == Mode.Draw) PieMenu(st)
            lesson?.let { LessonCard(it, st, Modifier.align(if (wide) Alignment.BottomStart else Alignment.BottomEnd).padding(start = if (wide) 0.dp else 58.dp, bottom = if (wide) 0.dp else 4.dp)) }
            // شريط الأدوات الجانبي
            if (!pro) Column(Modifier.align(Alignment.CenterStart).padding(8.dp).shadow(6.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp))
                .background(Brand.Surface).padding(4.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                when (st.mode) {
                    Mode.Draw -> {
                        ToolButton(Ic.Wand, "تنظيف الرسومات") { st.cleanToolsOpen = true }
                        ToolButton(Ic.Brush, "فرشاة", st.tool == Tool.Brush) { st.tool = Tool.Brush }
                        ToolButton(Ic.Eraser, "ممحاة", st.tool == Tool.Eraser) { st.tool = Tool.Eraser }
                        ToolButton(Ic.Lasso, "تحديد", st.tool == Tool.Select) { st.tool = Tool.Select }
                        fun act(t: Tool) = Act(toolIcon(t), t.label, st.tool == t) { st.tool = t }
                        ToolGroup(Ic.Shapes, "أشكال ونص", listOf(Tool.Line, Tool.Rect, Tool.Ellipse, Tool.Text).map(::act), light = true)
                        ToolGroup(Ic.Fill, "تعبئة ولون", listOf(Tool.Fill, Tool.Bucket, Tool.Picker).map(::act), light = true)
                        ToolGroup(Ic.Nodes, "تعديل الخطوط", listOf(Tool.Pen, Tool.Smooth, Tool.Magnet, Tool.Thicken, Tool.Thin, Tool.Cut, Tool.Smudge, Tool.Hook, Tool.HideEdge).map(::act), light = true)
                    }
                    Mode.Rig -> {
                        ToolButton(Ic.Plus, "إضافة عظمة", st.rigTool == RigTool.Add) { st.rigTool = RigTool.Add }
                        ToolButton(Ic.Move, "تحريك العظمة", st.rigTool == RigTool.Pose) { st.rigTool = RigTool.Pose }
                        ToolButton(Ic.Wand, "بناء الهيكل تلقائياً") { st.autoBuild(false) { replaceAsk = true } }
                        ToolButton(Ic.Tree, "شجرة الهيكل", panel == "skeleton") { panel = if (panel == "skeleton") null else "skeleton" }
                        ToolButton(Ic.Character, "فهم الشخصية", panel == "character") { panel = if (panel == "character") null else "character" }
                        ToolButton(Ic.Turn, "الاتجاهات 360°", panel == "views") { panel = if (panel == "views") null else "views" }
                        ToolButton(Ic.Joystick, "ترتيب العصي", st.ctlEdit) { st.ctlEdit = !st.ctlEdit }
                        ToolButton(Ic.Wind, "الفيزياء والمؤثرات", panel == "fx") { panel = if (panel == "fx") null else "fx" }
                        ToolButton(Ic.Music, "الصوت", panel == "audio") { panel = if (panel == "audio") null else "audio" }
                    }
                    Mode.Animate -> {
                        PoseMode.entries.forEach { m ->
                            ToolButton(when (m) { PoseMode.Rotate -> Ic.Rig; PoseMode.Ik -> Ic.Ik; PoseMode.Move -> Ic.Move }, m.label, st.poseMode == m) { st.poseMode = m }
                        }
                        KeyingMenu(st) { open -> ToolButton(Ic.Key, "شنو يتسجّل", false, onClick = open) }
                        val track = rememberVideoTracker(st)
                        ToolButton(Ic.Joystick, "إظهار العصي", st.showControllers) { st.showControllers = !st.showControllers }
                        ToolGroup(Ic.Panel, "لوحات الحركة", listOf(Act(Ic.Track, "تتبّع نقطة بفيديو") { track() },
                            Act(Ic.Turn, "الاتجاهات 360°", panel == "views") { panel = if (panel == "views") null else "views" },
                            Act(Ic.Wind, "الفيزياء والمؤثرات", panel == "fx") { panel = if (panel == "fx") null else "fx" },
                            Act(Ic.Music, "الصوت", panel == "audio") { panel = if (panel == "audio") null else "audio" },
                            Act(Ic.Frames, "مكتبة الوضعيات والحركات", panel == "library") { panel = if (panel == "library") null else "library" },
                            Act(Ic.Layers, "ورقة التعريض", panel == "xsheet") { panel = if (panel == "xsheet") null else "xsheet" }), light = true)
                    }
                }
                if (st.mode != Mode.Draw && s.bones.isNotEmpty()) ToolButton(Ic.LiveStage, "نقل حي") { st.liveStage = true }
                if (s.bones.isNotEmpty()) ToolButton(Ic.Joystick, "حركة حرة") { st.freeMotion = true }
                ToolButton(Ic.Film, "تحريك وإنتاج") { st.playing = false; st.production = true }
                ToolButton(Ic.Panel, "أدوات الاستوديو") { st.playing = false; st.studioTools = true }
                ToolButton(Ic.Cursor, "ماوس متحرك", com.risha.studio.ui.VirtualMouse.on) { com.risha.studio.ui.VirtualMouse.toggle() }
                BoneButtons(st) { icon, label, on, click -> ToolButton(icon, label, on, onClick = click) }
                HorizontalDivider(Modifier.width(34.dp).padding(vertical = 2.dp), color = Brand.Line)
                ToolButton(Ic.Spark, "ميزات ريشة", panel == "plus") { panel = if (panel == "plus") null else "plus" }
                ToolButton(Ic.Settings, "أدوات متقدمة") { st.playing = false; st.advancedOpen = true }
                ToolButton(Ic.Layers, "الطبقات", panel == "layers") { panel = if (panel == "layers") null else "layers" }
                ToolButton(Ic.Palette, "الألوان", panel == "color") { panel = if (panel == "color") null else "color" }
                ToolButton(Ic.Settings, "إعدادات", panel == "settings") { panel = if (panel == "settings") null else "settings" }
            }
            // لون حالي + زر ملاءمة
            // بالوسط حتى ما تغطي أول عصا تحكم بالزاوية
            Row(Modifier.align(Alignment.TopCenter).padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(36.dp).shadow(4.dp, CircleShape).clip(CircleShape).background(Color(st.color)).border(3.dp, Color.White, CircleShape)
                    .semantics { contentDescription = com.risha.studio.ui.tr("اللون الحالي") }.clickable { panel = if (panel == "color") null else "color" })
                Spacer(Modifier.width(8.dp))
                Text("${(st.view.scale * 100).toInt()}٪", fontSize = 12.sp, color = Brand.DeepPurple, fontWeight = FontWeight.Bold,
                    modifier = Modifier.clip(RoundedCornerShape(50)).background(Brand.Surface).clickable { st.viewInit = false; st.touch() }.padding(horizontal = 10.dp, vertical = 6.dp))
            }
            // شريط إجراءات التحديد
            if (st.selIds.isNotEmpty()) Row(Modifier.align(Alignment.TopCenter).padding(top = 56.dp).shadow(6.dp, RoundedCornerShape(16.dp))
                .clip(RoundedCornerShape(16.dp)).background(Brand.Surface).padding(4.dp)) {
                Text("${st.selIds.size} محدد", modifier = Modifier.align(Alignment.CenterVertically).padding(horizontal = 8.dp), fontSize = 12.sp, color = Brand.Muted)
                ToolButton(Ic.Redo, "تدوير 15°") { st.rotateSelection(15f) }
                ToolButton(Ic.Undo, "تدوير -15°") { st.rotateSelection(-15f) }
                ToolButton(Ic.Plus, "تكبير") { st.scaleSelection(1.1f) }
                ToolButton(Ic.Zoom, "تصغير") { st.scaleSelection(1 / 1.1f) }
                ToolButton(Ic.Flip, "قلب أفقي") { st.flipSelection() }
                ToolButton(Ic.FlipV, "قلب عمودي") { st.flipSelectionV() }
                ToolButton(Ic.Palette, "تلوين باللون الحالي") { st.recolorSelection() }
                // العمليات على الأشكال + تحويل الخط لشكل + النقل لطبقة
                var shapeMenu by remember { mutableStateOf(false) }
                Box {
                    ToolButton(Ic.Shapes, "عمليات الأشكال") { shapeMenu = true }
                    DropdownMenu(shapeMenu, { shapeMenu = false }) {
                        listOf("union" to "توحيد", "subtract" to "طرح (الأول ناقص الباقي)", "intersect" to "تقاطع", "exclude" to "استبعاد (بدون المشترك)").forEach { (k, v) ->
                            DropdownMenuItem({ Text(v) }, { shapeMenu = false; st.booleanSelection(k) })
                        }
                        DropdownMenuItem({ Text("تحويل الخط لشكل مملوء") }, { shapeMenu = false; st.outlineSelection() })
                        st.project.summary.layers.filter { it.id != st.layerId && it.kind == "draw" && it.symbolOf == null && !it.locked }.forEach { l ->
                            DropdownMenuItem({ Text("نقل لطبقة «${l.name}»") }, { shapeMenu = false; st.moveSelectionTo(l.id) })
                        }
                    }
                }
                ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { st.deleteSelection() }
                ToolButton(Ic.Close, "إلغاء التحديد") { st.clearSelection() }
            }
            // اللوحات المنبثقة
            Box(Modifier.align(Alignment.CenterEnd).padding(8.dp)) {
                when (panel) {
                    "layers" -> LayersPanel(st) { panel = null }
                    "color" -> ColorPanel(st) { panel = null }
                    "settings" -> SettingsPanel(st, onClose = { panel = null })
                    "skeleton" -> SkeletonPanel(st) { panel = null }
                    "character" -> CharacterPanel(st) { panel = null }
                    "views" -> ViewsPanel(st) { panel = null }
                    "fx" -> FxPanel(st) { panel = null }
                    "audio" -> PanelBox("الصوت", { panel = null }) { AudioPanelContent(st) }
                    "xsheet" -> PanelBox("ورقة التعريض (X-Sheet)", { panel = null }) { XSheetContent(st) }
                    "plus" -> PanelBox("ميزات ريشة", { panel = null; st.lab = null }) { LabPanelContent(st) }
                    "library" -> PanelBox("مكتبة الوضعيات والحركات", { panel = null }) { PoseLibraryContent(st) }
                }
                if (st.brushLibrary) BrushLibrary(st) { st.brushLibrary = false }
            }
            // حالة العظام: بالجهة المقابلة حتى تبقى ويا أي لوحة ثانية
            st.floatRef?.let { FloatingRef(it, Modifier.align(Alignment.TopStart)) { st.floatRef = null } }
            if (st.boneStatus) BoneStatusPanel(st, null, Modifier.align(Alignment.CenterStart).width(240.dp).fillMaxHeight()) { st.boneStatus = false }
            if (tall && tallProps) Box(Modifier.align(Alignment.BottomCenter).heightIn(max = 260.dp).fillMaxWidth()) { ProProps(st) }
            if (st.mode != Mode.Draw && !pro) RigHint(st, Modifier.align(Alignment.BottomCenter).padding(8.dp))
        }
        // بالعرضي: خيارات الأداة لوحة جانبية ثابتة
        if (wide && st.sidePanel) Box(Modifier.width(230.dp).fillMaxHeight()) { ProProps(st) }
        if (tall) ProRightColumn(st, panel, { panel = if (panel == it) null else it }, tallProps) { tallProps = !tallProps }
        }
        }
        // ───── خيارات الأداة ─────
        if (!pro) {
            if (st.mode == Mode.Draw && st.tool in setOf(Tool.Brush, Tool.Eraser, Tool.Line, Tool.Rect, Tool.Ellipse, Tool.Fill)) BrushBar(st)
            if (st.mode == Mode.Draw && st.tool in setOf(Tool.Bucket, Tool.Pen, Tool.Smooth, Tool.Magnet, Tool.Thicken, Tool.Thin, Tool.Cut, Tool.Smudge, Tool.Hook, Tool.HideEdge)) LineToolBar(st)
            if (st.mode == Mode.Rig) RigBar(st)
            if (st.mode == Mode.Animate || (st.mode == Mode.Rig && st.ctlEdit)) ControllerBar(st)
        }
        if (pro) DarkPanel { Timeline(st, compact = true) } else Timeline(st)
    }
    }
    }

    if (st.cleanToolsOpen) CleanToolsDialog(st) { st.cleanToolsOpen = false }
    if (st.moreOpen) MoreFeaturesDialog(st) { st.moreOpen = false }
    if (st.advancedOpen) AdvancedToolsDialog(st) { st.advancedOpen = false }
    if (st.spacingOpen) SpacingDialog(st) { st.spacingOpen = false }
    if (st.perform == "video") com.risha.studio.perform.VideoMotionScreen(st) { st.perform = null }
    st.perform?.takeIf { it != "video" }?.let { how -> androidx.compose.ui.window.Popup(properties = androidx.compose.ui.window.PopupProperties(focusable = true, clippingEnabled = false)) { com.risha.studio.perform.PerformScreen(st, how == "mic", { st.perform = "video" }) { st.perform = null } } }
    if (st.drawingOpen) DrawingScreen(st) { st.drawingOpen = false }
    if (st.turnOpen) TurnaroundDialog(st) { st.turnOpen = false }
    if (st.jointsOpen) JointFixerDialog(st) { st.jointsOpen = false }
    if (st.castOpen) AddCharacterDialog(st) { st.castOpen = false }
    st.stage?.let { s -> DirectorDialog(st, s) { st.stage = null } }
    if (st.speakOpen) SpeakDialog(st) { st.speakOpen = false }
    if (st.faceOpen) FaceDialog(st) { st.faceOpen = false }
    if (st.macroOpen) MacroDialog(st) { st.macroOpen = false }
    if (st.ref3dOpen) Ref3DDialog(st) { st.ref3dOpen = false }
    st.textAt?.let { (tx, ty) -> TextDialog(onDismiss = { st.textAt = null }) { t, size, bold, anim, hold -> st.textAt = null
        when (anim) { 0 -> st.addText(t, size, tx, ty, bold); else -> st.animateText(t, size, tx, ty, bold, anim == 2, hold) } } }
    val notifyAsk = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) {}
    if (exportOpen) ExportDialog(st, onDismiss = { exportOpen = false }) { fmt, scale, transparent, to, border, _, done ->
        if (android.os.Build.VERSION.SDK_INT >= 33 && androidx.core.content.ContextCompat.checkSelfPermission(ctx, android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED)
            runCatching { notifyAsk.launch(android.Manifest.permission.POST_NOTIFICATIONS) }
        runCatching { com.risha.studio.export.ExportJobs.start(ctx, project, fmt, st.frame, scale, transparent, to, border) }
            .onSuccess { if (!it) { done(); st.message = "أكو تصدير شغال هسه، استنى يخلص" } }
            .onFailure { done(); st.message = "فشل التصدير: ${it.message}" }
    }
    // النتيجة تطلع هنا حتى لو المستخدم سدّ نافذة التصدير أو طلع من التطبيق ورجع
    com.risha.studio.export.ExportJobs.done?.let { d ->
        LaunchedEffect(d) {
            com.risha.studio.export.ExportJobs.done = null; exportOpen = false
            val f = d.file
            if (f == null) st.message = "فشل التصدير: ${d.error}" else {
                st.message = if (d.uri != null) "تم الحفظ في ${if (d.format.mime.startsWith("video")) "الأفلام" else if (d.format.mime.startsWith("image")) "الصور" else "التنزيلات"}/Risha:\n${f.name}" else "الملف جاهز: ${f.name}"
                d.note?.let { st.message = st.message + "\n" + it }
                runCatching { shareFile(ctx, f, d.format.mime) }
            }
        }
    }
    if (replaceAsk) ConfirmDialog("استبدال الهيكل الحالي؟", "يوجد هيكل وربط يدوي. البناء التلقائي يستبدلهم (تقدر تتراجع بعدين).", "استبدال",
        onDismiss = { replaceAsk = false }) { replaceAsk = false; st.autoBuild(true) {} }
    st.pendingBuild?.let { rep ->
        AlertDialog(onDismissRequest = {}, title = { Text("معاينة الهيكل التلقائي") }, text = { Text(rep + "\nشوف العظام على اللوحة، تعتمدها؟") },
            confirmButton = { TextButton({ st.approveBuild() }) { Text("اعتماد") } }, dismissButton = { TextButton({ st.cancelBuild() }) { Text("إلغاء", color = Brand.RoosterRed) } })
    }
    info?.let { com.risha.studio.info.InfoScreen(it) { info = null } }
    if (presetOpen) PresetDialog(st) { presetOpen = false }
    st.message?.let { m -> AlertDialog(onDismissRequest = { st.message = null }, confirmButton = { TextButton({ st.message = null }) { Text("حسناً") } }, text = { Text(m) }) }
}

@Composable
private fun ModeBar(st: WorkState) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp)).background(Brand.Surface).padding(4.dp)) {
        Mode.entries.forEach { m ->
            val sel = st.mode == m
            Row(Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(if (sel) Brand.buttonGradient else androidx.compose.ui.graphics.SolidColor(Color.Transparent))
                .clickable { st.mode = m }.padding(vertical = 8.dp), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                Icon(when (m) { Mode.Draw -> Ic.Brush; Mode.Rig -> Ic.Bone; Mode.Animate -> Ic.Film }, if (sel) Color.White else Brand.DeepPurple, 18.dp)
                Spacer(Modifier.width(6.dp))
                Text(m.label, color = if (sel) Color.White else Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 14.sp)
            }
        }
    }
}

@Composable
private fun BrushBar(st: WorkState) {
    Column(Modifier.fillMaxWidth().background(panelBg()).padding(horizontal = 12.dp, vertical = 4.dp)) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            if (st.tool == Tool.Eraser && st.selIds.isNotEmpty()) FilterChip(st.eraseSelected, { st.eraseSelected = !st.eraseSelected }, { Text("المحدد بس", fontSize = 12.sp) })
            if (st.tool == Tool.Line) FilterChip(st.line45, { st.line45 = !st.line45 }, { Text("كل ٤٥°", fontSize = 12.sp) })
            Text("مسطرة:", fontSize = 12.sp, color = Brand.Muted)
            listOf(0 to "بدون", 1 to "متوازي", 2 to "منظور نقطة", 3 to "منظور نقطتين", 4 to "منحنية").forEach { (m, l) ->
                FilterChip(st.ruler == m, { st.ruler = m }, { Text(l, fontSize = 12.sp) })
            }
        }
        if (st.ruler == 4) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(if (st.curveRuler == null) "ماكو مسطرة بعد" else "المسطرة جاهزة", fontSize = 12.sp, color = Brand.Muted)
            FilterChip(st.rulerCapture, { st.rulerCapture = !st.rulerCapture; if (st.rulerCapture) st.message = "ارسم شكل المسطرة هسه (ما ينحسب رسم)" }, { Text("ارسم المسطرة", fontSize = 12.sp) })
            listOf("قوس" to 0, "موجة" to 1, "دائرة" to 2).forEach { (n, k) -> AssistChip({ st.presetCurveRuler(k) }, { Text(n, fontSize = 12.sp) }) }
            if (st.curveRuler != null) AssistChip({ st.curveRuler = null }, { Text("شيلها", fontSize = 12.sp) })
        }
        if (st.ruler == 1) LabeledSlider("زاوية المسطرة", st.rulerAngle, -90f..90f, "${st.rulerAngle.toInt()}°") { st.rulerAngle = it }
        if (st.ruler >= 2) {
            LabeledSlider("خط الأفق", st.horizon, 0f..1f, "${(st.horizon * 100).toInt()}٪") { st.horizon = it }
            LabeledSlider("نقطة التلاشي 1", st.vp1x, -1f..2f, "${(st.vp1x * 100).toInt()}") { st.vp1x = it }
            if (st.ruler == 3) LabeledSlider("نقطة التلاشي 2", st.vp2x, -1f..2f, "${(st.vp2x * 100).toInt()}") { st.vp2x = it }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("تناظر:", fontSize = 12.sp, color = Brand.Muted)
            listOf(0 to "بدون", 1 to "↔", 2 to "↕", 3 to "✚", 6 to "✲ 6", 8 to "✲ 8").forEach { (m, l) ->
                FilterChip(st.symmetry == m, { st.symmetry = m }, { Text(l, fontSize = 12.sp) })
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            FilterChip(st.smartStroke, { st.smartStroke = !st.smartStroke }, { Text("الخط الذكي (يعدّل الخط والدائرة والمربع)", fontSize = 12.sp) })
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("ارسم على:", fontSize = 12.sp, color = Brand.Muted)
            listOf(1 to "هذا الإطار", 2 to "إطارين", 4 to "4 إطارات", 8 to "8", 24 to "24").forEach { (n, l) ->
                FilterChip(st.multiFrames == n, { st.multiFrames = n }, { Text(l, fontSize = 12.sp) })
            }
        }
        if (st.tool == Tool.Fill || st.tool == Tool.Rect || st.tool == Tool.Ellipse) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("تدرّج للأشكال:", fontSize = 12.sp, color = Brand.Muted)
            Box(Modifier.size(22.dp).clip(CircleShape).background(Color(st.color)).border(1.dp, Color(0x33000000), CircleShape))
            AssistChip({ st.setGradient(false, st.color, 0f) }, { Text("← خطي", fontSize = 12.sp) })
            AssistChip({ st.setGradient(false, st.color, 90f) }, { Text("↓ خطي", fontSize = 12.sp) })
            AssistChip({ st.setGradient(true, st.color) }, { Text("◎ دائري", fontSize = 12.sp) })
            AssistChip({ st.setGradient(null, 0) }, { Text("بدون", fontSize = 12.sp) })
        }
        if (st.tool == Tool.Fill || st.tool == Tool.Rect || st.tool == Tool.Ellipse) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("نقش:", fontSize = 12.sp, color = Brand.Muted)
            listOf(1 to "خطوط", 2 to "نقاط", 3 to "شطرنج", 4 to "تشبيك").forEach { (k, n) -> AssistChip({ st.setPattern(k, st.color, st.patternSize, st.patternAngle) }, { Text(n, fontSize = 12.sp) }) }
        }
        if (st.tool == Tool.Fill || st.tool == Tool.Rect || st.tool == Tool.Ellipse) {
            LabeledSlider("حجم النقش", st.patternSize, 4f..80f, "${st.patternSize.toInt()}") { st.patternSize = it }
            LabeledSlider("ميلان النقش", st.patternAngle, -90f..90f, "${st.patternAngle.toInt()}°") { st.patternAngle = it }
        }
        if (st.tool == Tool.Brush) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            FilterChip(st.brushPreset != null, { st.brushLibrary = !st.brushLibrary }, { Text(st.brushPreset?.name ?: "مكتبة الفرش (${Brushes.all.size})", fontSize = 12.sp) },
                leadingIcon = { Icon(Ic.Brush, Brand.SunnyOrange, 16.dp) })
            BrushKind.entries.forEach { b ->
                FilterChip(st.brushPreset == null && st.brush == b, { st.usePreset(null); st.brush = b }, { Text(b.label, fontSize = 12.sp) }, leadingIcon = {
                    Icon(when (b) { BrushKind.Pen -> Ic.Pen; BrushKind.Ink -> Ic.Brush; BrushKind.Pencil -> Ic.Pencil; BrushKind.Marker -> Ic.Marker
                        BrushKind.Chalk, BrushKind.Crayon -> Ic.Pencil; BrushKind.Charcoal -> Ic.Thick; BrushKind.Watercolor -> Ic.Bucket; BrushKind.Spray -> Ic.Spark }, panelTitle(), 16.dp)
                })
            }
        }
        LabeledSlider("الحجم", st.size, 1f..120f, "${st.size.toInt()}") { st.size = it }
        if (st.tool != Tool.Eraser) LabeledSlider("الشفافية", st.opacity, 0.05f..1f, "${(st.opacity * 100).toInt()}٪") { st.opacity = it }
        if (st.tool == Tool.Brush) LabeledSlider("تثبيت الخط", st.stabilizer, 0f..1f, "${(st.stabilizer * 100).toInt()}٪") { st.stabilizer = it }
    }
}

@Composable
fun LabeledSlider(label: String, v: Float, range: ClosedFloatingPointRange<Float>, text: String, on: (Float) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, fontSize = 12.sp, color = panelMuted(), modifier = Modifier.width(70.dp))
        Slider(v, on, valueRange = range, modifier = Modifier.weight(1f).height(30.dp),
            colors = SliderDefaults.colors(thumbColor = Pro.Accent, activeTrackColor = Pro.Accent, inactiveTrackColor = if (LocalPanelDark.current) Pro.Line else Brand.SoftPeach))
        Text(text, fontSize = 12.sp, color = panelTitle(), fontWeight = FontWeight.Bold, modifier = Modifier.width(44.dp))
    }
}

@Composable
private fun RigBar(st: WorkState) {
    var rename by remember { mutableStateOf(false) }
    val bone = st.project.summary.bones.firstOrNull { it.id == st.selBone }
    Row(Modifier.fillMaxWidth().background(panelBg()).horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(bone?.name?.let { ArNames.ar(it) } ?: "لا عظمة مختارة", fontWeight = FontWeight.Bold, color = panelTitle(), fontSize = 13.sp)
        AssistChip({ st.bindLayerAuto() }, { Text("ربط مرن للطبقة") }, leadingIcon = { Icon(Ic.Link, panelTitle(), 16.dp) })
        AssistChip({ st.attachLayerRigid() }, { Text("تثبيت الطبقة بالعظمة") }, enabled = bone != null)
        AssistChip({ st.makeIk() }, { Text("سلسلة IK") }, enabled = bone != null)
        AssistChip({ rename = true }, { Text("تسمية") }, enabled = bone != null)
        AssistChip({ st.unbindLayer() }, { Text("فك ربط الطبقة") })
        AssistChip({ st.detachLayer() }, { Text("فك التثبيت") })
        AssistChip({ st.deleteBone() }, { Text("حذف العظمة", color = Brand.RoosterRed) }, enabled = bone != null)
    }
    if (rename && bone != null) {
        var n by remember { mutableStateOf(bone.name) }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { rename = false }, title = { Text("اسم العظمة") }, text = { OutlinedTextField(n, { n = it }, singleLine = true) },
            confirmButton = { TextButton({ st.renameBone(n); rename = false }) { Text("حفظ") } }, dismissButton = { TextButton({ rename = false }) { Text("إلغاء") } })
    }
}

@Composable
private fun RigHint(st: WorkState, modifier: Modifier) {
    val t = when {
        st.mode == Mode.Rig && st.rigTool == RigTool.Add -> "اسحب لرسم عظمة. ابدأ من طرف عظمة لتصبح ابنتها."
        st.mode == Mode.Rig -> "اسحب عظمة لتعديل وضع الراحة (بدون مفاتيح)."
        else -> "اسحب عظمة: يُسجَّل مفتاح تلقائياً عند الإطار ${st.panelFrame + 1} (${st.poseMode.label})."
    }
    Text(t, fontSize = 12.sp, color = Color.White, modifier = modifier.clip(RoundedCornerShape(3.dp)).background(if (LocalPanelDark.current) Pro.Bg else Color(0xCC5B124F)).padding(horizontal = 10.dp, vertical = 6.dp))
}

/** زرّين صغار يمين الخط الزمني: + يضيف إطار بعد الحالي، − يحذف الإطار الي واقف عليه. */
@Composable
private fun FrameStepButtons(st: WorkState) {
    Row(Modifier.padding(end = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        listOf("+" to "إضافة إطار", "−" to "حذف هالإطار").forEach { (t, d) ->
            Box(Modifier.size(26.dp).clip(RoundedCornerShape(7.dp)).background(if (t == "+") Brand.SunnyOrange else Brand.RoosterRed)
                .semantics { contentDescription = com.risha.studio.ui.tr(d) }
                .clickable { if (t == "+") st.insertFrame() else st.deleteFrame() }, contentAlignment = Alignment.Center) {
                Text(t, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** رقم الإطار لوحده: وقت التشغيل يتجدد هو بس. */
@Composable
private fun FrameCounter(st: WorkState, frames: Int, compact: Boolean, onClick: () -> Unit) =
    Text("${st.frame + 1} / $frames", fontWeight = FontWeight.Bold, color = if (compact) Ws.Text else Brand.DeepPurple, fontSize = 13.sp, softWrap = false, maxLines = 1,
        modifier = Modifier.clickable(onClick = onClick).padding(horizontal = 6.dp))

@Composable
private fun MarkerNow(st: WorkState, markers: Map<Int, String>, onClick: () -> Unit) {
    markers[st.frame]?.let { Text("⚑ $it", fontSize = 11.sp, color = Brand.RoosterRed, maxLines = 1, modifier = Modifier.padding(start = 6.dp).widthIn(max = 140.dp).clickable(onClick = onClick)) }
}

@Composable
private fun Timeline(st: WorkState, compact: Boolean = false) {
    val s = st.project.summary
    var timing by remember { mutableStateOf(false) }
    var markEdit by remember { mutableStateOf(false) }
    val markers = remember(st.tick, s) { runCatching { (st.project.call("markers", org.json.JSONObject(), touch = false) as org.json.JSONObject).let { o -> o.keys().asSequence().associate { it.toInt() to o.getString(it) } } }.getOrDefault(emptyMap()) }
    val tags = remember(st.tick, s) { runCatching { (st.project.call("more_get", org.json.JSONObject(), touch = false) as org.json.JSONObject).optJSONObject("key_tags")?.let { o -> o.keys().asSequence().associate { it.toInt() to o.getInt(it) } } }.getOrNull() ?: emptyMap() }
    val keys = remember(st.tick, st.selBone) { st.selBone?.let { s.keyFramesOf(it) } ?: s.keyFrames }
    val cells = remember(st.tick, st.layerId) { st.layer?.cells?.map { it.frame }?.toSet() ?: emptySet() }
    // موجة الصوت على الإطارات: أعلى قيمة لكل المقاطع الشغّالة بكل إطار
    val actx = androidx.compose.ui.platform.LocalContext.current
    val wave by produceState<FloatArray?>(null, st.audioRev, s.frames, s.fps) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching {
            val clips = com.risha.studio.export.AudioMix.clips(st.project).filter { !it.muted }
            if (clips.isEmpty()) null else FloatArray(s.frames).also { out ->
                clips.forEach { c -> val e = com.risha.studio.export.AudioMix.clipEnvelope(actx, st.project, c)
                    for (k in e.indices) { val f = c.start.toInt() + k; if (f in out.indices) out[f] = maxOf(out[f], e[k]) } }
            }
        }.getOrNull() }
    }
    Column(Modifier.fillMaxWidth().background(if (compact) Ws.Bar else Brand.Surface).padding(bottom = 4.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp).then(if (compact) Modifier.height(34.dp) else Modifier.horizontalScroll(rememberScrollState())), verticalAlignment = Alignment.CenterVertically) {
            FrameStepButtons(st)
            ToolButton(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل") { st.playing = !st.playing }
            FrameCounter(st, s.frames, compact) { timing = true }
            Text("${s.fps} إ/ث", fontSize = 11.sp, color = Brand.Muted, softWrap = false, maxLines = 1, modifier = Modifier.clickable { timing = true })
            ToolButton(Ic.Onion, "قشر البصل", st.onion) { st.onion = !st.onion }
            var quick by remember { mutableStateOf(false) }
            ToolButton(Ic.Viewer, "العارض السريع") { st.playing = false; quick = true }
            ToolButton(Ic.Flip, "قلب العرض (فحص المراية)", st.view.flipped) { st.toggleFlipView() }
            ToolButton(Ic.FlipV, "قلب الطول (فوق ↔ جوه)", st.view.flippedV) { st.toggleFlipViewV() }
            ToolButton(Ic.Gray, "عرض رمادي (فحص الضوء والظل)", st.grayView) { st.grayView = !st.grayView }
            if (!compact) FlipStrip(st)
            if (quick) QuickViewer(st) { quick = false }
            MarkerNow(st, markers) { markEdit = true }
            if (compact) Spacer(Modifier.weight(1f))
            ToolButton(Ic.Key, "علامة على هالإطار", remember(markers) { androidx.compose.runtime.derivedStateOf { markers.containsKey(st.frame) } }.value, tint = Brand.RoosterRed) { markEdit = true }
            ToolButton(Ic.Grid, "فواصل كل ٢ أو ٣", st.guideStep != 0) { st.guideStep = when (st.guideStep) { 0 -> 2; 2 -> 3; else -> 0 }; st.message = if (st.guideStep == 0) "انشالت الفواصل" else "فواصل كل ${st.guideStep} إطارات" }
            if (st.mode == Mode.Draw) {
                ToolButton(Ic.Plus, "خلية رسم جديدة") { st.newCell(false) }
                ToolButton(Ic.Copy, "نسخ الخلية") { st.newCell(true) }
                ToolButton(Ic.Frames, "رسومات وسيطة بين الرسمتين") { st.spacingOpen = true }
                ToolButton(Ic.Clock, "الرسمات على الاثنين") { st.retime(2) }
                ToolButton(Ic.Speed, "ذهاب وإياب") { st.pingPong() }
                ToolButton(Ic.Spark, "خطوط تركيز نحو الوسط") { st.speedLines("radial") }
                ToolButton(Ic.Trash, "حذف الخلية", tint = Brand.RoosterRed) { st.removeCell() }
            } else {
                ToolButton(Ic.Key, "حذف مفاتيح الإطار", tint = Brand.RoosterRed) { st.clearKeys() }
                EasingMenu(st) { open -> ToolButton(Ic.MotionPath, "التنعيم", onClick = open) }
                ToolButton(Ic.Turn, "تكرار الحركة لنهاية المشهد") { st.toggleCycle() }
            }
        }
        val state = androidx.compose.foundation.lazy.rememberLazyListState()
        // يتحرك الشريط بس من يطلع المؤشر برّه الظاهر، مو كل إطار
        LaunchedEffect(state) { androidx.compose.runtime.snapshotFlow { st.frame }.collect { f -> if (st.playing) { val v = state.layoutInfo.visibleItemsInfo; if (v.isEmpty() || f <= v.first().index || f >= v.last().index - 1) state.scrollToItem((f - 4).coerceAtLeast(0)) } } }
        val tm = androidx.compose.ui.text.rememberTextMeasurer(256)
        val num = androidx.compose.material3.LocalTextStyle.current.copy(fontSize = 9.sp)
        LazyRow(state = state, modifier = Modifier.fillMaxWidth().height(if (compact) 30.dp else 40.dp).padding(horizontal = 6.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            items(s.frames) { i ->
                // كل خلية عنصر واحد مرسوم رسم، والمؤشر ينقرا وقت الرسم بس: حركته ما تبني الواجهة من جديد
                Box(Modifier.width(26.dp).fillMaxHeight().clip(RoundedCornerShape(6.dp)).drawBehind {
                    val sel = st.frame == i; val w = size.width; val h = size.height
                    val guide = st.guideStep
                    drawRect(if (sel) Brand.SunnyOrange else if (compact) (if (i in cells) Ws.Btn.copy(alpha = 0.9f) else Ws.Bar2) else if (i in cells) Brand.SoftPeach else Brand.Cream)
                    wave?.getOrNull(i)?.takeIf { it > 0.03f }?.let { a -> val hh = h * a * 0.75f
                        drawRoundRect(Brand.SkyBlue.copy(alpha = 0.55f), Offset(w / 2 - 7.dp.toPx(), (h - hh) / 2), Size(14.dp.toPx(), hh), CornerRadius(2.dp.toPx())) }
                    if (guide != 0 && i % guide == 0) drawRect(Brand.SunnyOrange, Offset(if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) w - 2.dp.toPx() else 0f, 0f), Size(2.dp.toPx(), h))
                    val t = tm.measure("${i + 1}", num); drawText(t, if (sel) Color.White else Brand.Muted, Offset((w - t.size.width) / 2, 0f))
                    val tag = tags[i]
                    if (tag != null) drawCircle(when (tag) { 1 -> Brand.RoosterRed; 2 -> Brand.SkyBlue; else -> Color(0xFF2FA35A) }, 5.dp.toPx(), Offset(w / 2, h - 8.dp.toPx()))
                    else if (i in keys) drawRoundRect(if (sel) Color.White else Brand.VividPurple, Offset(w / 2 - 4.dp.toPx(), h - 12.dp.toPx()), Size(8.dp.toPx(), 8.dp.toPx()), CornerRadius(2.dp.toPx()))
                    if (i in cells) drawRect(Brand.RoosterRed, Offset(if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) w - 3.dp.toPx() else 0f, h / 4), Size(3.dp.toPx(), h / 2))
                    if (i in markers) { val f = tm.measure("⚑", num); drawText(f, Brand.RoosterRed, Offset(if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) 0f else w - f.size.width, 0f)) }
                }.semantics { text = androidx.compose.ui.text.AnnotatedString("${i + 1}"); selected = st.frame == i }.clickable { st.playing = false; st.frame = i })
            }
        }
    }
    if (markEdit) {
        var t by remember { mutableStateOf(markers[st.frame] ?: "") }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { markEdit = false }, title = { Text("علامة على الإطار ${st.frame + 1}") },
            text = { OutlinedTextField(t, { t = it }, singleLine = true, placeholder = { Text("مثلاً: هنا يبدي يركض") }) },
            confirmButton = { TextButton({ st.run { st.project.call("set_marker", org.json.JSONObject().put("frame", st.frame).put("text", t)) }; st.touch(); markEdit = false }) { Text("حفظ") } },
            dismissButton = { TextButton({ st.run { st.project.call("set_marker", org.json.JSONObject().put("frame", st.frame).put("text", "")) }; st.touch(); markEdit = false }) { Text("شيل العلامة") } })
    }
    if (timing) {
        var fps by remember { mutableStateOf(s.fps.toString()) }
        var frames by remember { mutableStateOf(s.frames.toString()) }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { timing = false }, title = { Text("التوقيت") }, text = {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(fps, { fps = it.filter(Char::isDigit).take(2) }, label = { Text("إطار/ثانية") }, singleLine = true, modifier = Modifier.weight(1f))
                OutlinedTextField(frames, { frames = it.filter(Char::isDigit).take(4) }, label = { Text("الإطارات") }, singleLine = true, modifier = Modifier.weight(1f))
            }
        }, confirmButton = { TextButton({ st.setTiming((fps.toIntOrNull() ?: s.fps).coerceIn(1, 60), (frames.toIntOrNull() ?: s.frames).coerceIn(1, 3600)); timing = false }) { Text("حفظ") } },
            dismissButton = { TextButton({ timing = false }) { Text("إلغاء") } })
    }
}

@Composable
private fun PanelBox(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.width(290.dp).heightIn(max = 460.dp).shadow(12.dp, RoundedCornerShape(22.dp)).clip(RoundedCornerShape(22.dp)).background(Brand.Card).padding(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 16.sp, modifier = Modifier.weight(1f))
            ToolButton(Ic.Close, "إغلاق", onClick = onClose)
        }
        content()
    }
}

@Composable
private fun LayersPanel(st: WorkState, onClose: () -> Unit) {
    val s = st.project.summary
    var del by remember { mutableStateOf<Long?>(null) }
    var rename by remember { mutableStateOf<Long?>(null) }
    var more by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(false) }
    PanelBox("الطبقات", onClose) {
        val pickImage = rememberImageLayerPicker(st)
        val pickRef = rememberImageLayerPicker(st, 0.5f)
        val stopMotion = rememberStopMotionCamera(st)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AssistChip({ st.addLayer() }, { Text("طبقة جديدة") }, leadingIcon = { Icon(Ic.Plus, Brand.SunnyOrange, 16.dp) })
            AssistChip({ pickImage() }, { Text("صورة من المعرض") }, leadingIcon = { Icon(Ic.Plus, Brand.SunnyOrange, 16.dp) })
            AssistChip({ pickRef() }, { Text("صورة مرجع شفافة") }, leadingIcon = { Icon(Ic.Image, Brand.SunnyOrange, 16.dp) })
            AssistChip({ stopMotion() }, { Text("لقطة كاميرا") }, leadingIcon = { Icon(Ic.Plus, Brand.SunnyOrange, 16.dp) })
        }
        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
            FilterChip(st.movingLayersOnly, { st.movingLayersOnly = !st.movingLayersOnly }, { Text("المتحركة بس", fontSize = 11.sp) })
            var find by remember { mutableStateOf("") }
            if (s.layers.size > 5) OutlinedTextField(find, { find = it }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("دوّر على طبقة", fontSize = 12.sp) })
            val extra = remember(st.tick, s) { runCatching { st.project.call("more_get", org.json.JSONObject(), touch = false) as org.json.JSONObject }.getOrNull() }
            val movingBones = s.tracks.filter { it.targetType == "bone" }.map { it.targetId }.toHashSet()
            val movingLayers = s.tracks.filter { it.targetType == "layer" }.map { it.targetId }.toHashSet()
            s.layers.withIndex().reversed().filter { (_, l) -> !st.movingLayersOnly || l.cells.size > 1 || l.id in movingLayers || (l.bone != null && l.bone in movingBones) }.filter { (_, l) -> find.isBlank() || l.name.contains(find.trim(), ignoreCase = true) }.forEach { (idx, l) ->
                val tint = extra?.optJSONObject("colors")?.optLong(l.id.toString(), 0L) ?: 0L
                val note = extra?.optJSONObject("notes")?.optString(l.id.toString()).orEmpty()
                if (tint != 0L) Box(Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(Color(tint.toInt())))
                if (note.isNotEmpty()) Text("📝 $note", fontSize = 11.sp, color = Brand.Muted, maxLines = 2)
                val sel = l.id == st.layerId
                Column(Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(14.dp))
                    .background(if (sel) Color(0x22DC3A30) else Brand.Surface).border(1.dp, if (sel) Brand.SunnyOrange else Brand.Line, RoundedCornerShape(14.dp))
                    .clickable { st.layerId = l.id; st.clearSelection() }.padding(8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(if (l.kind == "image") Ic.Image else Ic.Brush, Brand.VividPurple, 16.dp)
                        Spacer(Modifier.width(6.dp))
                        Column(Modifier.weight(1f)) {
                            Text(ArNames.ar(l.name), fontWeight = FontWeight.Bold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            val bone = l.bone?.let { b -> s.bones.firstOrNull { it.id == b }?.name }
                            Text(listOfNotNull("${l.cells.sumOf { it.strokes }} خط", bone?.let { "🦴 $it" }, l.blend.takeIf { it != "normal" }).joinToString(" · "), fontSize = 10.sp, color = Brand.Muted)
                        }
                        Box(Modifier.size(30.dp).clickable { st.setLayer(l.id, "visible" to !l.visible) }, contentAlignment = Alignment.Center) { Icon(if (l.visible) Ic.Eye else Ic.EyeOff, Brand.DeepPurple, 18.dp) }
                        Box(Modifier.size(30.dp).clickable { st.setLayer(l.id, "locked" to !l.locked) }, contentAlignment = Alignment.Center) { Icon(if (l.locked) Ic.Lock else Ic.Unlock, Brand.DeepPurple, 18.dp) }
                    }
                    if (sel) {
                        LabeledSlider("الشفافية", l.opacity, 0f..1f, "${(l.opacity * 100).toInt()}٪") { st.setLayer(l.id, "opacity" to it.toDouble()) }
                        // الخيارات الباقية مطوية: الطبقات تبقى قريبة من الإصبع
                        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).clickable { more = !more }.padding(horizontal = 4.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(if (more) "إخفاء الخيارات" else "كل خيارات الطبقة", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = Brand.SunnyOrange, modifier = Modifier.weight(1f))
                            Icon(if (more) Ic.Up else Ic.Down, Brand.SunnyOrange, 16.dp)
                        }
                        if (more) {
                        Text("نمط الدمج", fontSize = 12.sp, color = Brand.Muted)
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            BLEND_MODES.forEach { (k, v) ->
                                FilterChip(l.blend == k, { st.setLayer(l.id, "blend" to k) }, { Text(v, fontSize = 11.sp) })
                            }
                        }
                        // القص بالطبقة الي تحت (مثل آيبس بينت): الرسم يبين بس فوق رسمة الطبقة الي تحته
                        val below = st.project.summary.layers.let { ls -> ls.getOrNull(ls.indexOfFirst { it.id == l.id } - 1) }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("قص بالطبقة الي تحت", fontSize = 13.sp, modifier = Modifier.weight(1f))
                            Switch(l.clip != null, { on -> st.setLayer(l.id, "clip" to if (on) below?.id else null) }, enabled = below != null || l.clip != null)
                        }
                        if (l.clip != null) Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("اعكس القص (يبين برّه الرسمة)", fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.weight(1f))
                            Switch(l.clipInvert, { st.setLayer(l.id, "clip_invert" to it) })
                        }
                        // الرموز: نسخة حيّة من الرسمة
                        if (l.kind == "draw") {
                            val srcName = l.symbolOf?.let { sid -> st.project.summary.layers.firstOrNull { it.id == sid }?.name }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                if (l.symbolOf == null) TextButton({ st.symbolInstance(l.id) }) { Icon(Ic.Symbol, Brand.DeepPurple, 16.dp); Spacer(Modifier.width(4.dp)); Text("سوّي نسخة رمز", fontSize = 12.sp) }
                                else {
                                    Text("نسخة من «${srcName ?: "؟"}»", fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.weight(1f))
                                    TextButton({ st.symbolUnlink(l.id) }) { Text("فكّ النسخة", fontSize = 12.sp) }
                                }
                            }
                            // حركة الطبقة كلها بهذا الإطار (تنحفظ مفتاح)
                            val mv = remember(st.tick, l.id, st.panelFrame) { st.layerMotion(l.id) }
                            LabeledSlider("تحريك يمين/يسار", mv[0], -st.project.summary.width.toFloat()..st.project.summary.width.toFloat(), "${mv[0].toInt()}") { st.setLayerMotion(l.id, "x", it) }
                            LabeledSlider("تحريك فوق/جوه", mv[1], -st.project.summary.height.toFloat()..st.project.summary.height.toFloat(), "${mv[1].toInt()}") { st.setLayerMotion(l.id, "y", it) }
                            LabeledSlider("لف", mv[2], -180f..180f, "${mv[2].toInt()}°") { st.setLayerMotion(l.id, "rot", it) }
                            LabeledSlider("الحجم", mv[3], 0.1f..4f, "${(mv[3] * 100).toInt()}٪") { st.setLayerMotion(l.id, "sx", it) }
                            // معادلة حركة (مثل wiggle(3,10) أو sin(t*2*pi)*40)
                            var exprCh by remember { mutableStateOf("y") }
                            var exprTxt by remember { mutableStateOf("sin(t*2*pi)*40") }
                            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                Text("معادلة على:", fontSize = 12.sp, color = Brand.Muted)
                                listOf("x" to "يمين/يسار", "y" to "فوق/جوه", "rot" to "لف°", "sx" to "حجم", "opacity" to "شفافية").forEach { (k, v) -> FilterChip(exprCh == k, { exprCh = k }, { Text(v, fontSize = 11.sp) }) }
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                OutlinedTextField(exprTxt, { exprTxt = it }, Modifier.weight(1f), singleLine = true, textStyle = androidx.compose.ui.text.TextStyle(fontSize = 13.sp, textDirection = androidx.compose.ui.text.style.TextDirection.Ltr))
                                TextButton({ st.bakeExpression(l.id, exprCh, exprTxt) }) { Text("طبّق") }
                            }
                            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                listOf("wiggle(3, 10)" to "رجفة", "sin(t*2*pi)*30" to "تموّج", "abs(sin(t*pi*2))*-60" to "نطّ", "t*90" to "لف مستمر").forEach { (e, n) -> AssistChip({ exprTxt = e }, { Text(n, fontSize = 11.sp) }) }
                            }
                            // العمق ثلاثي الأبعاد
                            var zd by remember(l.id) { mutableFloatStateOf(l.z3d) }
                            LabeledSlider("العمق (3D): ${if (zd > 0) "أبعد" else if (zd < 0) "أقرب" else "بالمسرح"}", zd, -1500f..6000f, "${zd.toInt()}") { zd = it }
                            if (zd != l.z3d) TextButton({ st.setZ3d(l.id, zd) }) { Text("ثبّت العمق") }
                            // أكثر من أب بأوزان
                            if (l.kind == "draw" && s.bones.size >= 2) {
                                var pa by remember(l.id) { mutableStateOf(l.parents.getOrNull(0)?.first) }
                                var pb by remember(l.id) { mutableStateOf(l.parents.getOrNull(1)?.first) }
                                var mix by remember(l.id) { mutableFloatStateOf(l.parents.getOrNull(1)?.second?.let { w -> w / (w + (l.parents[0].second)) } ?: 0.5f) }
                                Text("تتبع عظمتين بنفس الوقت (مثل كوب بإيدين):", fontSize = 12.sp, color = Brand.Muted)
                                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    s.bones.forEach { b -> FilterChip(pa == b.id, { pa = b.id }, { Text("١: ${ArNames.ar(b.name)}", fontSize = 11.sp) }) }
                                }
                                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    s.bones.forEach { b -> FilterChip(pb == b.id, { pb = b.id }, { Text("٢: ${ArNames.ar(b.name)}", fontSize = 11.sp) }) }
                                }
                                LabeledSlider("الميل للعظمة الثانية", mix, 0f..1f, "${(mix * 100).toInt()}٪") { mix = it }
                                Row {
                                    TextButton({ val a = pa; val b = pb; if (a != null && b != null && a != b) st.setParents(l.id, listOf(a to (1f - mix), b to mix)) else st.message = "اختار عظمتين مختلفات" }) { Text("اربط") }
                                    if (l.parents.isNotEmpty()) TextButton({ st.setParents(l.id, emptyList()) }) { Text("فكّ") }
                                }
                            }
                            // المكرّر
                            if (l.symbolOf == null) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                Text("كرّر كرمز:", fontSize = 12.sp, color = Brand.Muted)
                                AssistChip({ st.duplicateSymbol(l.id, "grid", 8, 120f) }, { Text("شبكة ×8", fontSize = 11.sp) })
                                AssistChip({ st.duplicateSymbol(l.id, "circle", 6, 150f) }, { Text("دائرة ×6", fontSize = 11.sp) })
                                AssistChip({ st.duplicateSymbol(l.id, "line", 5, 120f) }, { Text("صف ×5", fontSize = 11.sp) })
                            }
                        }
                        // مسار الحركة المرسوم: الطبقة تمشي على آخر خط بطبقة ثانية، من هذا الإطار لآخر المشهد
                        val others = st.project.summary.layers.filter { it.id != l.id && it.kind == "draw" }
                        if (others.isNotEmpty()) {
                            var pathMenu by remember { mutableStateOf(false) }
                            var orient by remember { mutableStateOf(true) }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box {
                                    TextButton({ pathMenu = true }) { Text("تمشي على مسار مرسوم…", fontSize = 12.sp) }
                                    DropdownMenu(pathMenu, { pathMenu = false }) {
                                        others.forEach { o -> DropdownMenuItem({ Text("آخر خط بـ«${o.name}»") }, { pathMenu = false; st.followPath(l.id, o.id, orient) }) }
                                    }
                                }
                                Text("تلف ويا الخط", fontSize = 11.sp, color = Brand.Muted)
                                Switch(orient, { orient = it })
                            }
                        }
                        LayerFxEditor(st, l.id)
                        if (l.kind == "draw") LineModsEditor(st, l.id)
                        if (l.kind == "draw") LatticeRow(st, l.id)
                        if (l.kind == "image") Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text("شبكة تشويه:", fontSize = 11.sp, color = Brand.Muted)
                            AssistChip({ st.run { st.project.call("mesh_bind", org.json.JSONObject().put("layer", l.id).put("cols", 10).put("rows", 10)); st.message = "صارت الصورة شبكة تنثني ويا العظام" } }, { Text("حوّلها لشبكة", fontSize = 11.sp) })
                            AssistChip({ st.meshRigid = !st.meshRigid; st.message = if (st.meshRigid) "مرّر إصبعك على المناطق الي ما لازم تنعوج (مثل الوجه)" else "انطفت فرشاة الصلابة" }, { Text(if (st.meshRigid) "✓ فرشاة الصلابة" else "فرشاة الصلابة", fontSize = 11.sp) })
                            AssistChip({ st.run { st.project.call("mesh_clear", org.json.JSONObject().put("layer", l.id)) } }, { Text("شيل الشبكة", fontSize = 11.sp) })
                        }
                        if (l.kind == "image") CleanupRow(st, l.id)
                        HookAttachRow(st, l.id)
                        Row {
                            ToolButton(Ic.Up, "للأعلى", enabled = idx < s.layers.size - 1) { st.moveLayer(l.id, idx + 1) }
                            ToolButton(Ic.Down, "للأسفل", enabled = idx > 0) { st.moveLayer(l.id, idx - 1) }
                            ToolButton(Ic.Copy, "تكرار") { st.duplicateLayer(l.id) }
                            ToolButton(Ic.Pen, "تسمية") { rename = l.id }
                            ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { del = l.id }
                        }
                        if (l.kind != "image") Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            if (idx > 0 && s.layers[idx - 1].kind != "image") AssistChip({ st.mergeDown(l.id) }, { Text("ادمج ويا الي تحت", fontSize = 11.sp) })
                            AssistChip({ st.drawAboveOnly(l.id) }, { Text("ارسم فوقها بس", fontSize = 11.sp) })
                            AssistChip({ st.layerId = l.id; st.flipLayer(false) }, { Text("قلب أفقي", fontSize = 11.sp) })
                            AssistChip({ st.layerId = l.id; st.flipLayer(true) }, { Text("قلب عمودي", fontSize = 11.sp) })
                            AssistChip({ st.clearLayer(l.id, false) }, { Text("فرّغ هالإطار", fontSize = 11.sp) })
                            AssistChip({ st.clearLayer(l.id, true) }, { Text("فرّغ كل الرسمات", fontSize = 11.sp) })
                        }
                        if (st.mode == Mode.Animate) Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("ترتيب متحرك:", fontSize = 11.sp, color = Brand.Muted)
                            TextButton({ st.layerOrderKey(l.id, 1.5f) }) { Text("قدّم من هذا الإطار", fontSize = 11.sp) }
                            TextButton({ st.layerOrderKey(l.id, -1.5f) }) { Text("أخّر", fontSize = 11.sp) }
                            TextButton({ st.layerOrderKey(l.id, 0f) }) { Text("عادي", fontSize = 11.sp) }
                        }
                    }
                    }
                }
            }
        }
    }
    del?.let { id -> ConfirmDialog("حذف الطبقة؟", "يمكنك التراجع بعد الحذف.", "حذف", onDismiss = { del = null }) { st.removeLayer(id) } }
    rename?.let { id ->
        var n by remember { mutableStateOf(s.layers.firstOrNull { it.id == id }?.name ?: "") }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { rename = null }, title = { Text("اسم الطبقة") }, text = { OutlinedTextField(n, { n = it }, singleLine = true) },
            confirmButton = { TextButton({ st.setLayer(id, "name" to n.take(60)); rename = null }) { Text("حفظ") } }, dismissButton = { TextButton({ rename = null }) { Text("إلغاء") } })
    }
}

@Composable
private fun ColorPanel(st: WorkState, onClose: () -> Unit) {
    val hsv = remember(st.color) { FloatArray(3).also { android.graphics.Color.colorToHSV(st.color, it) } }
    var h by remember(st.color) { mutableFloatStateOf(hsv[0]) }
    var sat by remember(st.color) { mutableFloatStateOf(hsv[1]) }
    var v by remember(st.color) { mutableFloatStateOf(hsv[2]) }
    var fam by remember { mutableIntStateOf(0) }
    fun apply() { st.color = android.graphics.Color.HSVToColor(floatArrayOf(h, sat, v)) }
    @Composable fun swatch(c: Int, size: androidx.compose.ui.unit.Dp = 30.dp) =
        Box(Modifier.size(size).clip(CircleShape).background(Color(c)).border(if (c == st.color) 3.dp else 1.dp, if (c == st.color) Brand.SunnyOrange else Brand.Line, CircleShape)
            .clickable { st.color = c; st.rememberColor() })
    PanelBox("استوديو الألوان (${ColorStudio.count} لون)", onClose) {
        Column(Modifier.heightIn(max = 470.dp).verticalScroll(rememberScrollState())) {
            LinkedPaletteSection(st)
            Box(Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(12.dp)).background(Color(st.color)))
            Text("#%06X".format(st.color and 0xFFFFFF), fontSize = 11.sp, color = Brand.Muted)
            LabeledSlider("الصبغة", h, 0f..360f, "${h.toInt()}°") { h = it; apply() }
            LabeledSlider("التشبع", sat, 0f..1f, "${(sat * 100).toInt()}") { sat = it; apply() }
            LabeledSlider("السطوع", v, 0f..1f, "${(v * 100).toInt()}") { v = it; apply() }
            if (st.recentColors.isNotEmpty()) {
                Text("الأخيرة", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) { st.recentColors.toList().forEach { swatch(it, 28.dp) } }
            }
            Text("ألوان متناسقة", fontSize = 12.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 4.dp))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                ColorStudio.harmony(st.color).forEach { (n, c) -> Column(horizontalAlignment = Alignment.CenterHorizontally) { swatch(c, 28.dp); Text(n, fontSize = 9.sp, color = Brand.Muted) } }
            }
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                FilterChip(fam == -1, { fam = -1 }, { Text("الأساسية", fontSize = 11.sp) })
                ColorStudio.families.forEachIndexed { i, (n, _) -> FilterChip(fam == i, { fam = i }, { Text(n, fontSize = 11.sp) }) }
            }
            val list = if (fam < 0) Brand.paintPalette else ColorStudio.families[fam].second
            list.chunked(7).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(5.dp), modifier = Modifier.padding(vertical = 2.dp)) { row.forEach { swatch(it) } }
            }
            TextButton({ st.run { st.project.exec(com.risha.studio.engine.cmd("set_doc", "background" to (st.color.toLong() and 0xFFFFFFFFL))) } }) { Text("اجعله لون الخلفية") }
        }
    }
}

@Composable
private fun SettingsPanel(st: WorkState, onClose: () -> Unit) {
    PanelBox("إعدادات اللوحة", onClose) {
        SwitchRow("رفض راحة اليد (الرسم بالقلم فقط، الإصبع يحرّك)", st.palmReject) { st.palmReject = it }
        SwitchRow("السماح بتدوير اللوحة بإصبعين", st.allowRotate) { st.allowRotate = it; if (!it) st.view = st.view.copy(rot = 0f) }
        SwitchRow("لمسات الأصابع: إصبعين تراجع، ثلاثة إعادة، أربعة تشغيل، وسحب بثلاثة تقليب", st.tapGestures) { st.tapGestures = it }
        SwitchRow("قشر البصل", st.onion) { st.onion = it }
        if (st.onion) {
            LabeledSlider("إطارات قبل", st.onionBefore.toFloat(), 0f..8f, "${st.onionBefore}") { st.onionBefore = it.toInt() }
            LabeledSlider("إطارات بعد", st.onionAfter.toFloat(), 0f..8f, "${st.onionAfter}") { st.onionAfter = it.toInt() }
            OnionColors(st)
            SwitchRow("بس الرسمات المفتاحية", st.onionKeysOnly) { st.onionKeysOnly = it }
            Text("التتبّع بالإزاحة (يحرك رسمة البصل السابقة حتى ترسم فوقها بمكان جديد):", fontSize = 12.sp, color = Brand.Muted)
            val sw = st.project.summary.width.toFloat(); val sh = st.project.summary.height.toFloat()
            LabeledSlider("إزاحة أفقية", st.traceDx, -sw / 2..sw / 2, "${st.traceDx.toInt()}") { st.traceDx = it }
            LabeledSlider("إزاحة عمودية", st.traceDy, -sh / 2..sh / 2, "${st.traceDy.toInt()}") { st.traceDy = it }
            LabeledSlider("دوران", st.traceRot, -45f..45f, "${st.traceRot.toInt()}°") { st.traceRot = it }
            TextButton({ st.traceDx = 0f; st.traceDy = 0f; st.traceRot = 0f }) { Text("رجّع البصل لمكانه") }
        }
        TextButton({ st.viewInit = false; st.touch() }) { Text("ملاءمة اللوحة للشاشة") }
    }
}

@Composable
private fun SwitchRow(t: String, v: Boolean, on: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(t, fontSize = 13.sp, modifier = Modifier.weight(1f))
        Switch(v, on, colors = SwitchDefaults.colors(checkedTrackColor = Brand.SunnyOrange))
    }
}

@Composable
internal fun ExportDialog(st: WorkState, onDismiss: () -> Unit, start: (Format, Float, Boolean, com.risha.studio.export.Reframe?, Boolean, (Float) -> Unit, () -> Unit) -> Unit) {
    var fmt by remember { mutableStateOf(Format.Mp4) }
    var scale by remember { mutableFloatStateOf(if (st.project.summary.width > 1920) 0.5f else 1f) }
    var transparent by remember { mutableStateOf(false) }
    // منصة النشر ومقاسها. null = مقاس المشروع
    var place by remember { mutableStateOf<com.risha.studio.export.Platform?>(null) }
    var size by remember { mutableIntStateOf(0) }
    var fill by remember { mutableStateOf(true) }
    var border by remember { mutableStateOf(true) }
    var checkProgress by remember { mutableStateOf<Float?>(null) }
    val progress = checkProgress ?: com.risha.studio.export.ExportJobs.progress.takeIf { com.risha.studio.export.ExportJobs.running }
    val s = st.project.summary
    val target = place?.takeIf { fmt == Format.Mp4 }?.let { it.sizes[size.coerceAtMost(it.sizes.size - 1)] }
    // فاحص التشوه: اختياري، مطفي إلى أن المستخدم يشغله
    var check by remember { mutableStateOf(false) }
    var checking by remember { mutableStateOf(false) }
    var tears by remember { mutableStateOf<List<Tear>?>(null) }
    val scope = rememberCoroutineScope()
    val canCheck = s.bones.isNotEmpty() && fmt != Format.Risha && fmt != Format.Timelapse && fmt != Format.Png && fmt != Format.Sticker && fmt != Format.StickerVideo
    val go = { checkProgress = null; start(fmt, scale, transparent, target?.let { com.risha.studio.export.Reframe(it.w, it.h, fill) }, border, {}) { onDismiss() } }
    // نافذة مضغوطة تنسحب لفوق وجوه، حتى بالعرضي (الشاشة قصيرة) يبين الفيديو والدقة
    com.risha.studio.ui.Dialog({ if (!checking) onDismiss() }) {
        Surface(shape = RoundedCornerShape(24.dp), color = Brand.Card) {
            Column(Modifier.widthIn(max = 560.dp).heightIn(max = (LocalConfiguration.current.screenHeightDp * 0.92f).dp).padding(18.dp)) {
                Text("تصدير", fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple)
                val found = tears
                if (found != null) Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(vertical = 8.dp)) {
                    TearList(found) { t -> st.playing = false; st.frame = t.worst; st.layerId = t.layer; onDismiss() }
                } else Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(vertical = 8.dp)) {
                    // أول شي تختار اللغة (المحرك الي راح يفتح الملف)، وبعدها الصيغة
                    Text("اللغة", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                    val hasRig = s.meta.containsKey("moho_rig")
                    val hasBones = s.bones.isNotEmpty()
                    val moho = fmt == Format.Moho || fmt == Format.MohoRig || fmt == Format.MohoBones || fmt == Format.MohoLua
                    val foreign = moho || fmt == Format.Adobe || fmt == Format.Blender || fmt == Format.Gltf
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(!foreign, { if (foreign) fmt = Format.Mp4 }, { Text("ريشة (فيديو وصور ومشروع)", fontSize = 13.sp) }, enabled = progress == null)
                        FilterChip(moho, { if (!moho) fmt = if (hasRig) Format.MohoRig else if (hasBones) Format.MohoBones else Format.Moho }, { Text("موهو", fontSize = 13.sp) }, enabled = progress == null)
                        FilterChip(fmt == Format.Adobe, { fmt = Format.Adobe }, { Text("أدوبي", fontSize = 13.sp) }, enabled = progress == null)
                        FilterChip(fmt == Format.Blender, { fmt = Format.Blender }, { Text("بلندر", fontSize = 13.sp) }, enabled = progress == null)
                        FilterChip(fmt == Format.Gltf, { fmt = Format.Gltf }, { Text("glTF", fontSize = 13.sp) }, enabled = progress == null)
                    }
                    if (foreign) {
                        // مشروع جاي من موهو: يرجع ملفه الأصلي بعظامه، أو رسم جاهز بدون عظام
                        if ((hasRig || hasBones) && moho) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            if (hasRig) FilterChip(fmt == Format.MohoRig, { fmt = Format.MohoRig }, { Text("بالعظام (الملف الأصلي)", fontSize = 13.sp) }, enabled = progress == null)
                            if (hasBones) FilterChip(fmt == Format.MohoBones, { fmt = Format.MohoBones }, { Text("بالعظام (من ريشة)", fontSize = 13.sp) }, enabled = progress == null)
                            if (hasBones) FilterChip(fmt == Format.MohoLua, { fmt = Format.MohoLua }, { Text("بإضافة Lua", fontSize = 13.sp) }, enabled = progress == null)
                            FilterChip(fmt == Format.Moho, { fmt = Format.Moho }, { Text("رسم جاهز بدون عظام", fontSize = 13.sp) }, enabled = progress == null)
                        }
                        Text(fmt.label, fontSize = 12.sp, color = Brand.DeepPurple, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.height(6.dp))
                        Text("الي ينتقل والي ما ينتقل:", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                        val lines = if (fmt == Format.MohoRig) listOf(
                            "✔ العظام والعظام الذكية والتبديل والرسومات: نفس ملفك الأصلي",
                            "✔ حركة العظام الي سويتها بريشة تصير مفاتيح على نفس العظام",
                            "✔ العظام الي ما لمستها تبقى بمفاتيحها الأصلية",
                            "✘ الرسم الجديد وتعديل الألوان والنقاط بريشة ما ينتقل",
                            "✘ العظام الي ضفتها بريشة ما تنتقل",
                        ) else if (fmt == Format.MohoBones) listOf(
                            "✔ العظام بنفس أسمائها وتسلسلها، والرسم مربوط بيها",
                            "✔ الحركة على الخط الزمني تصير مفاتيح قابلة للتعديل",
                            "✔ عصي التحكم والعظام الذكية تصير Smart Bones",
                            "✘ موهو ما بي أوزان ناعمة: إذا العميل حرّك حركة جديدة، المفاصل تنثني أصلب من ريشة",
                            "✘ الصور الملصقة والمؤثرات والتدرج والظل الداخلي والكاميرا ما تنتقل",
                        ) else if (fmt == Format.Gltf) listOf(
                            "✔ رسم الإطار الأول بألوانه، مربوط بعظامه",
                            "✔ حركة العظام على الخط الزمني",
                            "✘ تبديل الرسومات والصور والمؤثرات والكاميرا ما تنتقل",
                        ) else if (fmt == Format.MohoLua) listOf(
                            "✔ موهو ينشئ العظام والطبقات والأشكال بنفسه من داخله",
                            "✔ حركة العظام مفاتيح، وتأثير العصي محفوظ بيها",
                            "✘ لسه ما انفحصت على موهو حقيقي: جربها وكلي شيطلع",
                            "✘ عصي التحكم ما تنتقل كعصي، ولا سمك الخط المتغير ولا ترتيب الرسم المتحرك",
                        ) else buildList {
                            add("✔ الرسم والألوان وترتيب الطبقات وشفافيتها")
                            add("✔ الحركة كاملة إطار بإطار (مطابقة لريشة)")
                            add("✘ العظام وعصي التحكم ما تبقى عظام: الحركة تنكتب جاهزة")
                            if (fmt != Format.Adobe) { add("✘ الصور الملصقة والأقنعة وأنواع الدمج ما تنتقل"); add("✘ التدرج اللوني يصير لون واحد") }
                            else add("✔ الصور والأقنعة والتدرج وأنواع الدمج تنتقل")
                            add("✘ مؤثرات الطبقات ما تنتقل")
                        }
                        lines.forEach { Text(it, fontSize = 12.sp, color = if (it.startsWith("✔")) Color(0xFF2E7D32) else Brand.RoosterRed) }
                        Text(when (fmt) { Format.MohoLua -> "فك الضغط على الحاسبة واتبع ملف README."; Format.Moho, Format.MohoRig, Format.MohoBones -> "افتحه بموهو من ملف ← فتح."; Format.Adobe -> "فك الضغط: مجلد svg بيه إطار لكل صورة، وملف animation_lottie.json يفتح بـ After Effects (Bodymovin) أو أي مشغل Lottie."; Format.Gltf -> "يفتح ببلندر (File ← Import ← glTF) ومحركات الألعاب."; else -> "ببلندر: Scripting ← Open ← اختار الملف ← Run Script." }, fontSize = 11.sp, color = Brand.Muted)
                    } else {
                    Text("وين تنشره؟", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(fmt == Format.Mp4 && place == null, { fmt = Format.Mp4; place = null }, { Text("مقاس المشروع", fontSize = 13.sp) }, enabled = progress == null)
                        com.risha.studio.export.Platform.entries.forEach { p -> FilterChip(fmt == Format.Mp4 && place == p, { fmt = Format.Mp4; place = p; size = 0 }, { Text(p.label, fontSize = 13.sp) }, enabled = progress == null, leadingIcon = { com.risha.studio.ui.PlatformIcon(p, 22.dp) }) }
                    }
                    if (target != null) {
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            place!!.sizes.forEachIndexed { i, z -> FilterChip(size == i, { size = i }, { Text("${z.label}  ${z.w}×${z.h}", fontSize = 12.sp) }, enabled = progress == null) }
                        }
                        val same = kotlin.math.abs(target.w / target.h.toFloat() - s.width / s.height.toFloat()) < 0.01f
                        if (!same) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            FilterChip(fill, { fill = true }, { Text("يملي الشاشة ويلحق الشخصية", fontSize = 12.sp) }, enabled = progress == null)
                            FilterChip(!fill, { fill = false }, { Text("المشهد كامل بخلفية مغبشة", fontSize = 12.sp) }, enabled = progress == null)
                        }
                    }
                    Text("الصيغة", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                    // الفيديو أول شي
                    val order = listOf(Format.Mp4, Format.Gif, Format.Apng, Format.Png, Format.PngSeq, Format.Sprite, Format.Game, Format.Timelapse, Format.Sticker, Format.StickerVideo, Format.WebmClear, Format.Risha)
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        order.forEach { f ->
                            val l = when (f) { Format.Mp4 -> "🎬 فيديو MP4"; Format.Gif -> "GIF متحرك"; Format.Apng -> "APNG متحرك"; Format.Png -> "صورة PNG"; Format.PngSeq -> "تسلسل PNG"; Format.Game -> "حزمة ألعاب"; Format.Sticker -> "ملصق ثابت"; Format.StickerVideo -> "ملصق متحرك"; Format.WebmClear -> "فيديو شفاف WebM"; Format.Sprite -> "ورقة إطارات للألعاب"; Format.Timelapse -> "🎞 فيديو طريقة الرسم"; Format.Risha -> "ملف المشروع"; else -> f.label }
                            FilterChip(fmt == f, { fmt = f }, { Text(l, fontSize = 13.sp) }, enabled = progress == null)
                        }
                    }
                    Text(fmt.label, fontSize = 11.sp, color = Brand.Muted)
                    if (fmt == Format.Sticker || fmt == Format.StickerVideo) {
                        Text(if (fmt == Format.Sticker) "الإطار الحالي: الشخصية بس، بدون خلفية." else "من الإطار الحالي ولحد 3 ثواني: الشخصية بس، بدون خلفية وبدون صوت.", fontSize = 12.sp)
                        SwitchRow("حافة بيضة حول الشخصية", border) { border = it }
                    } else if (fmt != Format.Risha && target == null) {
                        Spacer(Modifier.height(8.dp))
                        // الدقة: المحرك يعيد رسم الخطوط بالحجم المطلوب (فكتور)، فالدقة العالية حادة مو تكبير صورة
                        val short = minOf(s.width, s.height).coerceAtLeast(1)
                        Text("الدقة", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf(0 to "حجم المشروع", 720 to "720p", 1080 to "1080p", 1440 to "2K", 2160 to "4K").forEach { (t, l) ->
                                val v = if (t == 0) 1f else t / short.toFloat()
                                FilterChip(kotlin.math.abs(scale - v) < 0.001f, { scale = v }, { Text(l, fontSize = 13.sp) }, enabled = progress == null)
                            }
                        }
                        Text("الناتج: ${(s.width * scale).toInt() / 2 * 2}×${(s.height * scale).toInt() / 2 * 2}", fontSize = 12.sp, color = Brand.DeepPurple, fontWeight = FontWeight.Bold)
                        LabeledSlider("مخصص", scale, 0.25f..4f, "×${"%.2f".format(scale)}") { scale = (it * 20).toInt() / 20f }
                        if (scale > 1.5f && fmt == Format.Gif) Text("ملف GIF بهالدقة راح يطلع كبير كلش، الأحسن فيديو MP4", fontSize = 11.sp, color = Brand.RoosterRed)
                        if (fmt == Format.Png || fmt == Format.PngSeq) SwitchRow("خلفية شفافة", transparent) { transparent = it }
                    }
                    }
                    if (canCheck) SwitchRow("افحص تشوه الشخصيات قبل التصدير", check) { if (progress == null) check = it }
                }
                progress?.let { LinearProgressIndicator({ it }, Modifier.fillMaxWidth().padding(vertical = 6.dp), color = Brand.SunnyOrange) }
                if (checking) Text("أفحص الشخصيات إطار إطار…", fontSize = 12.sp, color = Brand.Muted)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(onDismiss, enabled = !checking) { Text(if (com.risha.studio.export.ExportJobs.running) "خلّيه يكمل بالخلفية" else "إلغاء") }
                    Button({
                        if (!check || !canCheck || tears != null) { tears = null; go() }
                        else scope.launch {
                            checkProgress = 0f; checking = true
                            val r = withContext(Dispatchers.Default) { runCatching { checkDistortion(st.project) { checkProgress = it } } }
                            checking = false; checkProgress = null
                            r.onSuccess { if (it.isEmpty()) go() else tears = it }.onFailure { st.message = "ما گدرت أفحص: ${it.message}"; onDismiss() }
                        }
                    }, enabled = progress == null) { Text(if (tears != null) "صدّر على أي حال" else "تصدير") }
                }
            }
        }
    }
}


/** اللوحات الجانبية الداكنة بالعرضي: نفس عناصر الخصائص بألوان فحمية (ثيم داكن لعناصر Material). */
val LocalPanelDark = androidx.compose.runtime.staticCompositionLocalOf { false }
@Composable fun panelBg() = if (LocalPanelDark.current) Pro.Bar else Brand.Surface
@Composable fun panelTitle() = if (LocalPanelDark.current) Pro.Text else Brand.DeepPurple
@Composable fun panelMuted() = if (LocalPanelDark.current) Pro.Dim else Brand.Muted

@Composable
fun DarkPanel(content: @Composable () -> Unit) {
    val scheme = darkColorScheme(primary = Pro.Accent, onPrimary = Color.White, secondary = Pro.Accent, surface = Pro.Bar2, onSurface = Pro.Text,
        surfaceVariant = Pro.Selected, onSurfaceVariant = Pro.Text, outline = Pro.Line, secondaryContainer = Pro.Selected, onSecondaryContainer = Color.White, background = Pro.Bar)
    MaterialTheme(colorScheme = scheme, typography = MaterialTheme.typography, shapes = Shapes(small = RoundedCornerShape(3.dp), extraSmall = RoundedCornerShape(3.dp), medium = RoundedCornerShape(4.dp))) {
        CompositionLocalProvider(LocalPanelDark provides true) { content() }
    }
}

/** خيارات أدوات تعديل الخط والتعبئة الذكية. */
@Composable
fun LineToolBar(st: WorkState) {
    Column(Modifier.fillMaxWidth().background(Brand.Surface).padding(horizontal = 12.dp, vertical = 4.dp)) {
        when (st.tool) {
            Tool.Pen -> Column {
                Text("المس لتحط نقطة (اسحب حتى تعدّلها)، الخط يمر ناعم بكل النقاط. المس أول نقطة حتى تسكّر الشكل.", fontSize = 12.sp, color = Brand.Muted)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    AssistChip({ st.penCommit(closed = false, filled = false) }, { Text("خلّص الخط (${st.penPts.size} نقطة)", fontSize = 12.sp) })
                    AssistChip({ st.penCommit(closed = true, filled = st.penFill) }, { Text("سكّر الشكل", fontSize = 12.sp) })
                    FilterChip(st.penFill, { st.penFill = !st.penFill }, { Text("مملوء", fontSize = 12.sp) })
                    AssistChip({ if (st.penPts.isNotEmpty()) st.penPts.removeAt(st.penPts.size - 1); st.penPreview() }, { Text("امسح آخر نقطة", fontSize = 12.sp) })
                    AssistChip({ st.penPts.clear(); st.penPreview() }, { Text("إلغاء", fontSize = 12.sp) })
                }
            }
            Tool.Bucket -> Column {
                LabeledSlider("سد الفجوات", st.fillGap, 0f..40f, "${st.fillGap.toInt()} بكسل") { st.fillGap = it }
                FilterChip(st.fillRefAll, { st.fillRefAll = !st.fillRefAll }, { Text("عبّي حسب خطوط كل الطبقات (التلوين بطبقة لوحده)", fontSize = 12.sp) })
            }
            Tool.HideEdge -> Text("المس حافة الشكل حتى تنخفي بهالمكان. التعبئة تبقى.", fontSize = 12.sp, color = Brand.Muted)
            Tool.Cut -> Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                FilterChip(!st.trimMode, { st.trimMode = false }, { Text("قص بنقطة", fontSize = 12.sp) })
                FilterChip(st.trimMode, { st.trimMode = true }, { Text("امسح الزايد بين التقاطعات", fontSize = 12.sp) })
            }
            Tool.Hook -> Text("المس حتى تحط خطاف (مثل اليد)، وبكل إطار اسحبه لمكانه. بعدين من الطبقات اربط بيه طبقة ثانية (مثل الكوب) فتمشي وياه.", fontSize = 12.sp, color = Brand.Muted)
            else -> {
                LabeledSlider("حجم الفرشاة", st.size, 2f..120f, "${st.size.toInt()}") { st.size = it }
                if (st.tool != Tool.Magnet) LabeledSlider("القوة", st.sculptStrength, 0.05f..1f, "${(st.sculptStrength * 100).toInt()}٪") { st.sculptStrength = it }
            }
        }
    }
}

@Composable
fun TextDialog(onDismiss: () -> Unit, onOk: (String, Float, Boolean, Int, Int) -> Unit) {
    var t by remember { mutableStateOf("") }
    var size by remember { mutableFloatStateOf(64f) }
    var bold by remember { mutableStateOf(true) }
    var anim by remember { mutableIntStateOf(0) }
    var hold by remember { mutableIntStateOf(2) }
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = onDismiss, title = { Text("اكتب النص") },
        text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(t, { t = it }, Modifier.fillMaxWidth(), placeholder = { Text("مثلاً: ريشة") })
            LabeledSlider("الحجم", size, 16f..300f, "${size.toInt()}") { size = it }
            Row(verticalAlignment = Alignment.CenterVertically) { Checkbox(bold, { bold = it }); Text("عريض") }
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf("ثابت", "يطلع حرف حرف", "كلمة كلمة").forEachIndexed { i, n -> FilterChip(anim == i, { anim = i }, { Text(n, fontSize = 12.sp) }) }
            }
            if (anim != 0) LabeledSlider("كل خطوة تبقى", hold.toFloat(), 1f..12f, "$hold إطار") { hold = it.toInt() }
            Text("النص يصير رسمة تكدر تلوّنها وتحركها وتربطها بعظمة.", fontSize = 12.sp, color = Brand.Muted)
        } },
        confirmButton = { TextButton({ onOk(t, size, bold, anim, hold) }, enabled = t.isNotBlank()) { Text("إضافة") } },
        dismissButton = { TextButton(onDismiss) { Text("إلغاء") } })
}

/** مؤثرات الطبقة: ظل، توهج، ضبابية، ضبط ألوان. كل تغيير أمر واحد ينرجع بالتراجع. */
@Composable
fun LayerFxEditor(st: WorkState, layer: Long) {
    var open by remember(layer) { mutableStateOf(false) }
    val fx = remember(layer, st.project.summary) { st.layerEffects(layer) }
    fun has(k: String) = fx.any { it.optString("kind") == k }
    fun get(k: String) = fx.firstOrNull { it.optString("kind") == k }
    val offs = remember(layer, st.project.summary) { st.layerEffectsOff(layer) }
    var nodes by remember(layer) { mutableStateOf(false) }
    fun put(k: String, o: org.json.JSONObject?) {
        val keep = fx.indices.filter { fx[it].optString("kind") != k }
        val list = keep.map { fx[it] }.toMutableList(); val off = keep.map { offs.getOrElse(it) { false } }.toMutableList()
        val at = fx.indexOfFirst { it.optString("kind") == k }
        if (o != null) { o.put("kind", k); if (at >= 0) { list.add(at.coerceAtMost(list.size), o); off.add(at.coerceAtMost(off.size), offs.getOrElse(at) { false }) } else { list += o; off += false } }
        st.setEffectChain(layer, list, off)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        FilterChip(open || fx.isNotEmpty(), { open = !open }, { Text(if (fx.isEmpty()) "المؤثرات" else "المؤثرات (${fx.size})", fontSize = 12.sp) })
        if (fx.isNotEmpty()) AssistChip({ nodes = true }, { Text("محرر العقد", fontSize = 12.sp) }, leadingIcon = { Icon(Ic.Nodes, Brand.DeepPurple, 16.dp) })
    }
    if (nodes) NodeFxDialog(st, layer, fx, offs) { nodes = false }
    if (!open) return
    val black = 0xFF000000L; val yellow = 0xFFFFD34DL
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        FilterChip(has("shadow"), { put("shadow", if (has("shadow")) null else org.json.JSONObject().put("dx", 8).put("dy", 10).put("blur", 6).put("color", 0x80000000L)) }, { Text("ظل", fontSize = 12.sp) })
        FilterChip(has("glow"), { put("glow", if (has("glow")) null else org.json.JSONObject().put("radius", 10).put("color", yellow).put("strength", 1)) }, { Text("توهج", fontSize = 12.sp) })
        FilterChip(has("blur"), { put("blur", if (has("blur")) null else org.json.JSONObject().put("radius", 4)) }, { Text("ضبابية", fontSize = 12.sp) })
        FilterChip(has("motion_blur"), { put("motion_blur", if (has("motion_blur")) null else org.json.JSONObject().put("angle", 0).put("length", 16)) }, { Text("ضبابية حركة", fontSize = 12.sp) })
        FilterChip(has("pixelate"), { put("pixelate", if (has("pixelate")) null else org.json.JSONObject().put("size", 8)) }, { Text("بكسلة", fontSize = 12.sp) })
        FilterChip(has("crystallize"), { put("crystallize", if (has("crystallize")) null else org.json.JSONObject().put("size", 14)) }, { Text("تبلور", fontSize = 12.sp) })
        FilterChip(has("posterize"), { put("posterize", if (has("posterize")) null else org.json.JSONObject().put("levels", 4)) }, { Text("ملصق", fontSize = 12.sp) })
        val sw = st.project.summary.width.toFloat(); val sh = st.project.summary.height.toFloat()
        FilterChip(has("lens_flare"), { put("lens_flare", if (has("lens_flare")) null else org.json.JSONObject().put("x", sw * 0.2).put("y", sh * 0.2).put("size", minOf(sw, sh) * 0.25).put("strength", 1.0)) }, { Text("وهج عدسة", fontSize = 12.sp) })
        FilterChip(has("rainbow"), { put("rainbow", if (has("rainbow")) null else org.json.JSONObject().put("x", sw * 0.5).put("y", sh).put("radius", sw * 0.45).put("width", sw * 0.08).put("opacity", 0.5)) }, { Text("قوس قزح", fontSize = 12.sp) })
        FilterChip(has("wave"), { put("wave", if (has("wave")) null else org.json.JSONObject().put("amplitude", 6).put("wavelength", 30).put("speed", 0.05)) }, { Text("موجة", fontSize = 12.sp) })
        FilterChip(has("noise"), { put("noise", if (has("noise")) null else org.json.JSONObject().put("amount", 0.15).put("mono", true).put("animated", true)) }, { Text("ضجيج", fontSize = 12.sp) })
        FilterChip(has("chroma_key"), { put("chroma_key", if (has("chroma_key")) null else org.json.JSONObject().put("color", 0xFF00FF00L).put("tolerance", 0.25).put("softness", 0.1)) }, { Text("شيل الأخضر", fontSize = 12.sp) })
        FilterChip(has("adjust"), { put("adjust", if (has("adjust")) null else org.json.JSONObject().put("brightness", 0).put("contrast", 0).put("saturation", 0).put("hue", 0)) }, { Text("ألوان", fontSize = 12.sp) })
    }
    get("shadow")?.let { o ->
        LabeledSlider("إزاحة الظل", o.optDouble("dy", 10.0).toFloat(), 0f..60f, "${o.optInt("dy")}") { put("shadow", o.put("dx", it * 0.8).put("dy", it)) }
        LabeledSlider("نعومة الظل", o.optDouble("blur", 6.0).toFloat(), 0f..40f, "${o.optInt("blur")}") { put("shadow", o.put("blur", it)) }
    }
    get("glow")?.let { o ->
        LabeledSlider("حجم التوهج", o.optDouble("radius", 10.0).toFloat(), 1f..60f, "${o.optInt("radius")}") { put("glow", o.put("radius", it)) }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            listOf(yellow to "أصفر", 0xFFFFFFFFL to "أبيض", 0xFF5AD1FFL to "أزرق", 0xFFFF5A8AL to "وردي", black to "أسود").forEach { (c, n) ->
                FilterChip(o.optLong("color") == c, { put("glow", o.put("color", c)) }, { Text(n, fontSize = 11.sp) })
            }
        }
    }
    get("blur")?.let { o -> LabeledSlider("قوة الضبابية", o.optDouble("radius", 4.0).toFloat(), 1f..40f, "${o.optInt("radius")}") { put("blur", o.put("radius", it)) } }
    get("motion_blur")?.let { o ->
        LabeledSlider("طول الحركة", o.optDouble("length", 16.0).toFloat(), 2f..80f, "${o.optInt("length")}") { put("motion_blur", o.put("length", it)) }
        LabeledSlider("اتجاه الحركة", o.optDouble("angle").toFloat(), -180f..180f, "${o.optInt("angle")}°") { put("motion_blur", o.put("angle", it)) }
    }
    get("pixelate")?.let { o -> LabeledSlider("حجم البكسل", o.optDouble("size", 8.0).toFloat(), 2f..64f, "${o.optInt("size")}") { put("pixelate", o.put("size", it)) } }
    get("crystallize")?.let { o -> LabeledSlider("حجم البلورة", o.optDouble("size", 14.0).toFloat(), 3f..80f, "${o.optInt("size")}") { put("crystallize", o.put("size", it)) } }
    val sw2 = st.project.summary.width.toFloat(); val sh2 = st.project.summary.height.toFloat()
    get("lens_flare")?.let { o ->
        LabeledSlider("مكان الضوء أفقي", o.optDouble("x").toFloat(), 0f..sw2, "${o.optInt("x")}") { put("lens_flare", o.put("x", it)) }
        LabeledSlider("مكان الضوء عمودي", o.optDouble("y").toFloat(), 0f..sh2, "${o.optInt("y")}") { put("lens_flare", o.put("y", it)) }
        LabeledSlider("حجم الوهج", o.optDouble("size").toFloat(), 10f..maxOf(sw2, sh2), "${o.optInt("size")}") { put("lens_flare", o.put("size", it)) }
        LabeledSlider("الشدة", o.optDouble("strength", 1.0).toFloat(), 0.1f..2f, "×%.1f".format(o.optDouble("strength", 1.0))) { put("lens_flare", o.put("strength", it)) }
    }
    get("rainbow")?.let { o ->
        LabeledSlider("مركز أفقي", o.optDouble("x").toFloat(), 0f..sw2, "${o.optInt("x")}") { put("rainbow", o.put("x", it)) }
        LabeledSlider("مركز عمودي", o.optDouble("y").toFloat(), 0f..sh2 * 1.5f, "${o.optInt("y")}") { put("rainbow", o.put("y", it)) }
        LabeledSlider("نصف القطر", o.optDouble("radius").toFloat(), 10f..maxOf(sw2, sh2), "${o.optInt("radius")}") { put("rainbow", o.put("radius", it)) }
        LabeledSlider("العرض", o.optDouble("width").toFloat(), 4f..sw2 * 0.3f, "${o.optInt("width")}") { put("rainbow", o.put("width", it)) }
        LabeledSlider("الشفافية", o.optDouble("opacity", 0.5).toFloat(), 0.05f..1f, "${(o.optDouble("opacity", 0.5) * 100).toInt()}٪") { put("rainbow", o.put("opacity", it)) }
    }
    get("posterize")?.let { o -> LabeledSlider("عدد الدرجات", o.optDouble("levels", 4.0).toFloat(), 2f..16f, "${o.optInt("levels")}") { put("posterize", o.put("levels", it.toInt())) } }
    get("wave")?.let { o ->
        LabeledSlider("قوة الموجة", o.optDouble("amplitude", 6.0).toFloat(), 1f..40f, "${o.optInt("amplitude")}") { put("wave", o.put("amplitude", it)) }
        LabeledSlider("طول الموجة", o.optDouble("wavelength", 30.0).toFloat(), 4f..200f, "${o.optInt("wavelength")}") { put("wave", o.put("wavelength", it)) }
        LabeledSlider("سرعة الموجة", o.optDouble("speed").toFloat(), 0f..0.3f, "%.2f".format(o.optDouble("speed"))) { put("wave", o.put("speed", it)) }
    }
    get("noise")?.let { o -> LabeledSlider("قوة الضجيج", o.optDouble("amount", 0.15).toFloat(), 0.02f..0.6f, "${(o.optDouble("amount") * 100).toInt()}%") { put("noise", o.put("amount", it)) } }
    get("chroma_key")?.let { o ->
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            listOf("أخضر" to 0xFF00FF00L, "أزرق" to 0xFF0000FFL, "أبيض" to 0xFFFFFFFFL, "أسود" to 0xFF000000L).forEach { (n, c) ->
                FilterChip(o.optLong("color") == c, { put("chroma_key", o.put("color", c)) }, { Text(n, fontSize = 11.sp) })
            }
        }
        LabeledSlider("السماح", o.optDouble("tolerance", 0.25).toFloat(), 0f..0.8f, "${(o.optDouble("tolerance") * 100).toInt()}%") { put("chroma_key", o.put("tolerance", it)) }
    }
    get("adjust")?.let { o ->
        LabeledSlider("السطوع", o.optDouble("brightness").toFloat(), -0.5f..0.5f, "${(o.optDouble("brightness") * 100).toInt()}") { put("adjust", o.put("brightness", it)) }
        LabeledSlider("التباين", o.optDouble("contrast").toFloat(), -0.8f..1f, "${(o.optDouble("contrast") * 100).toInt()}") { put("adjust", o.put("contrast", it)) }
        LabeledSlider("التشبع", o.optDouble("saturation").toFloat(), -1f..1f, "${(o.optDouble("saturation") * 100).toInt()}") { put("adjust", o.put("saturation", it)) }
        LabeledSlider("دوران اللون", o.optDouble("hue").toFloat(), -180f..180f, "${o.optInt("hue")}°") { put("adjust", o.put("hue", it)) }
    }
}

/** مكتبة الوضعيات (تنحفظ من الإطار الحالي وتنطبق بأي إطار) والحركات (مدى مفاتيح ينلصق ويتكرر). */
@Composable
fun PoseLibraryContent(st: WorkState) {
    var tick by remember { mutableStateOf(0) }
    fun lib(kind: String) = run {
        runCatching { val a = st.project.call("library", org.json.JSONObject().put("kind", kind), touch = false) as org.json.JSONArray; (0 until a.length()).map { a.getJSONObject(it) } }.getOrDefault(emptyList())
    }
    var name by remember { mutableStateOf("") }
    var from by remember { mutableStateOf(0f) }
    var to by remember { mutableStateOf(st.project.summary.frames - 1f) }
    var repeat by remember { mutableStateOf(1f) }
    var mix by remember { mutableStateOf(1f) }
    val poses = remember(tick, st.project.summary) { lib("pose") }; val actions = remember(tick, st.project.summary) { lib("action") }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("الاسم (مثلاً: يرفع إيده)") })
        Text("الوضعيات", fontWeight = FontWeight.Bold)
        AssistChip({ st.run { st.project.call("save_pose", org.json.JSONObject().put("name", name.ifBlank { "وضعية ${poses.size + 1}" }).put("frame", st.frame)); tick++; st.message = "انحفظت الوضعية من الإطار ${st.frame + 1}" } }, { Text("احفظ وضعية الإطار الحالي") })
        LabeledSlider("قوة التطبيق", mix, 0.1f..1f, "${(mix * 100).toInt()}٪") { mix = it }
        poses.forEachIndexed { i, o ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                val thumb = remember(tick, i, st.project.summary.layers) { poseThumb(st, i) }
                if (thumb != null) androidx.compose.foundation.Image(thumb.asImageBitmap(), o.optString("name"), Modifier.width(64.dp).padding(end = 6.dp))
                Text(o.optString("name"), Modifier.weight(1f))
                TextButton({ st.run { st.project.call("apply_pose", org.json.JSONObject().put("index", i).put("frame", st.frame).put("blend", mix.toDouble())) } }) { Text("طبّق هنا") }
                ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { st.run { st.project.call("delete_library_item", org.json.JSONObject().put("kind", "pose").put("index", i)); tick++ } }
            }
        }
        HorizontalDivider(color = Brand.Line)
        Text("الحركات", fontWeight = FontWeight.Bold)
        val last = (st.project.summary.frames - 1).toFloat().coerceAtLeast(1f)
        LabeledSlider("من إطار", from, 0f..last, "${from.toInt() + 1}") { from = it.coerceAtMost(to - 1) }
        LabeledSlider("إلى إطار", to, 1f..last, "${to.toInt() + 1}") { to = it.coerceAtLeast(from + 1) }
        AssistChip({ st.run { st.project.call("save_action", org.json.JSONObject().put("name", name.ifBlank { "حركة ${actions.size + 1}" }).put("from", from.toInt()).put("to", to.toInt())); tick++; st.message = "انحفظت الحركة" } }, { Text("احفظ هالمدى كحركة") })
        LabeledSlider("كم مرة تتكرر", repeat, 1f..10f, "${repeat.toInt()}") { repeat = it }
        actions.forEachIndexed { i, o ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${o.optString("name")} · ${o.optDouble("length").toInt()} إطار", Modifier.weight(1f))
                TextButton({ st.run { st.project.call("apply_action", org.json.JSONObject().put("index", i).put("frame", st.frame).put("repeat", repeat.toInt())); st.message = "انلصقت الحركة من الإطار ${st.frame + 1}" } }) { Text("الصق") }
                TextButton({ st.run { st.project.call("add_strip", org.json.JSONObject().put("index", i).put("start", st.frame).put("repeat", repeat.toInt())); tick++; st.message = "صار شريط حركة من الإطار ${st.frame + 1} (المفاتيح ما تغيّرت)" } }) { Text("كشريط") }
                ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { st.run { st.project.call("delete_library_item", org.json.JSONObject().put("kind", "action").put("index", i)); tick++ } }
            }
        }
        HorizontalDivider(color = Brand.Line)
        Text("طبقات الحركة (أشرطة فوق المفاتيح)", fontWeight = FontWeight.Bold)
        val strips = remember(tick, st.project.summary) { runCatching { val a = st.project.call("strips", org.json.JSONObject(), touch = false) as org.json.JSONArray; (0 until a.length()).map { a.getJSONObject(it) } }.getOrDefault(emptyList()) }
        if (strips.isEmpty()) Text("ماكو أشرطة. اختار حركة واضغط «كشريط» حتى تنحط بالإطار الحالي بدون ما تكتب مفاتيح.", fontSize = 12.sp, color = Brand.Muted)
        val lastF = (st.project.summary.frames - 1).toFloat().coerceAtLeast(1f)
        strips.forEach { o ->
            val id = o.getLong("id")
            fun upd(k: String, v: Any) = st.run { st.project.call("update_strip", org.json.JSONObject().put("id", id).put(k, v)); tick++ }
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(Color(0xFFF6F0EA)).padding(8.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("${o.optString("name")} · ${o.optDouble("length").toInt()} إطار × ${o.optInt("repeat")}", Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 13.sp)
                    FilterChip(o.optBoolean("additive"), { upd("additive", !o.optBoolean("additive")) }, { Text("إضافي", fontSize = 11.sp) })
                    ToolButton(if (o.optBoolean("muted")) Ic.EyeOff else Ic.Eye, "كتم", !o.optBoolean("muted")) { upd("muted", !o.optBoolean("muted")) }
                    ToolButton(Ic.Trash, "حذف الشريط", tint = Brand.RoosterRed) { st.run { st.project.call("remove_strip", org.json.JSONObject().put("id", id)); tick++ } }
                }
                LabeledSlider("يبدي من إطار", o.optDouble("start").toFloat(), 0f..lastF, "${o.optInt("start") + 1}") { upd("start", it.toInt()) }
                LabeledSlider("التكرار", o.optInt("repeat").toFloat(), 1f..20f, "${o.optInt("repeat")}") { upd("repeat", it.toInt()) }
                LabeledSlider("السرعة", o.optDouble("speed", 1.0).toFloat(), 0.25f..4f, "×%.2f".format(o.optDouble("speed", 1.0))) { upd("speed", it.toDouble()) }
                LabeledSlider("التأثير", o.optDouble("influence", 1.0).toFloat(), 0f..1f, "${(o.optDouble("influence", 1.0) * 100).toInt()}٪") { upd("influence", it.toDouble()) }
            }
        }
        Text("المكتبة والأشرطة تنحفظ داخل ملف المشروع.", fontSize = 12.sp, color = Brand.Muted)
    }
}

/** ورقة التعريض: الصفوف إطارات والأعمدة طبقات الرسم. ● بداية رسمة، │ نفس الرسمة مستمرة. */
@Composable
fun XSheetContent(st: WorkState) {
    val s = st.project.summary
    val layers = s.layers.filter { it.kind == "draw" }.asReversed()
    if (layers.isEmpty()) { Text("ماكو طبقات رسم"); return }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        AssistChip({ st.run { st.project.call("shift_cells", org.json.JSONObject().put("layer", st.layerId).put("from", st.frame + 1).put("by", 1)) } }, { Text("طوّل +1") })
        AssistChip({ st.run { st.project.call("shift_cells", org.json.JSONObject().put("layer", st.layerId).put("from", st.frame + 1).put("by", -1)) } }, { Text("قصّر −1") })
        val ctx = androidx.compose.ui.platform.LocalContext.current
        AssistChip({ st.run {
            val m = (st.project.call("markers", org.json.JSONObject(), touch = false) as org.json.JSONObject).let { o -> o.keys().asSequence().associate { it.toInt() to o.getString(it) } }
            val f = java.io.File(ctx.cacheDir, "xsheet/" + st.project.summary.name.ifBlank { "risha" } + "-xsheet.pdf")
            com.risha.studio.export.XSheetPdf.write(st.project, m, f)
            com.risha.studio.home.shareFile(ctx, f, "application/pdf")
        } }, { Text("PDF") })
    }
    Text("اختار خانة، و«طوّل» يخلي الرسمة تبقى إطار زيادة (الي بعدها تتأخر).", fontSize = 11.sp, color = Brand.Muted)
    val scroll = rememberScrollState()
    Column(Modifier.heightIn(max = 420.dp).verticalScroll(scroll).horizontalScroll(rememberScrollState())) {
        Row {
            Text("#", Modifier.width(32.dp), fontSize = 11.sp, fontWeight = FontWeight.Bold)
            layers.forEach { l -> Text(ArNames.ar(l.name), Modifier.width(64.dp), fontSize = 11.sp, fontWeight = FontWeight.Bold, maxLines = 1) }
        }
        for (f in 0 until s.frames) {
            Row(Modifier.background(if (f == st.frame) Brand.SunnyOrange.copy(alpha = 0.25f) else Color.Transparent)) {
                Text("${f + 1}", Modifier.width(32.dp), fontSize = 11.sp)
                layers.forEach { l ->
                    val starts = l.cells.firstOrNull { it.frame == f }
                    val active = l.cells.lastOrNull { it.frame <= f }
                    val mark = when { starts != null -> if (starts.strokes > 0) "● ${l.cells.indexOf(starts) + 1}" else "○" ; active != null -> "│"; else -> "" }
                    val sel = l.id == st.layerId && f == st.frame
                    Box(Modifier.width(64.dp).height(22.dp).border(0.5.dp, Brand.Line).background(if (sel) Brand.SunnyOrange.copy(alpha = 0.5f) else Color.Transparent)
                        .clickable { st.layerId = l.id; st.frame = f }, contentAlignment = Alignment.Center) { Text(mark, fontSize = 11.sp) }
                }
            }
        }
    }
}


/** معدّلات الخطوط للطبقة: ما تغيّر الرسمة، تنطبق وقت العرض والتصدير. */
@Composable
fun LineModsEditor(st: WorkState, layerId: Long) {
    var tick by remember { mutableStateOf(0) }
    val mods = remember(tick, layerId, st.project.summary) {
        runCatching { (st.project.call("layer", org.json.JSONObject().put("id", layerId), touch = false) as org.json.JSONObject).optJSONArray("line_mods") ?: org.json.JSONArray() }.getOrDefault(org.json.JSONArray())
    }
    fun get(k: String): org.json.JSONObject? = (0 until mods.length()).map { mods.getJSONObject(it) }.firstOrNull { it.optString("kind") == k }
    fun put(k: String, o: org.json.JSONObject?) = st.run {
        val list = (0 until mods.length()).map { mods.getJSONObject(it) }.filter { it.optString("kind") != k }.toMutableList()
        if (o != null) list += o.put("kind", k)
        st.project.call("set_line_mods", org.json.JSONObject().put("layer", layerId).put("mods", org.json.JSONArray(list)))
        tick++
    }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("الخطوط:", fontSize = 11.sp, color = Brand.Muted)
        FilterChip(get("thickness") != null, { put("thickness", if (get("thickness") != null) null else org.json.JSONObject().put("factor", 1.5)) }, { Text("سُمك", fontSize = 11.sp) })
        FilterChip(get("boil") != null, { put("boil", if (get("boil") != null) null else org.json.JSONObject().put("amount", 1.5).put("every", 2)) }, { Text("رجفة يدوية", fontSize = 11.sp) })
        FilterChip(get("taper") != null, { put("taper", if (get("taper") != null) null else org.json.JSONObject().put("amount", 0.3)) }, { Text("أطراف رفيعة", fontSize = 11.sp) })
        FilterChip(get("calligraphy") != null, { put("calligraphy", if (get("calligraphy") != null) null else org.json.JSONObject().put("angle", 45).put("ratio", 0.2)) }, { Text("قلم حبر", fontSize = 11.sp) })
        FilterChip(get("ink_brush") != null, { put("ink_brush", if (get("ink_brush") != null) null else org.json.JSONObject().put("amount", 0.8)) }, { Text("فرشاة صينية", fontSize = 11.sp) })
    }
    get("calligraphy")?.let { o ->
        LabeledSlider("زاوية رأس القلم", o.optDouble("angle", 45.0).toFloat(), -90f..90f, "${o.optInt("angle")}°") { put("calligraphy", o.put("angle", it.toDouble())) }
        LabeledSlider("أرفع جزء", o.optDouble("ratio", 0.2).toFloat(), 0.05f..1f, "${(o.optDouble("ratio", 0.2) * 100).toInt()}٪") { put("calligraphy", o.put("ratio", it.toDouble())) }
    }
    get("ink_brush")?.let { o -> LabeledSlider("قوة الفرشاة", o.optDouble("amount", 0.8).toFloat(), 0.1f..1f, "${(o.optDouble("amount", 0.8) * 100).toInt()}٪") { put("ink_brush", o.put("amount", it.toDouble())) } }
    // نمط الخط (مثل Flare): متقطع، منقّط، شرطة ونقطة، متعرج، متموّج، خشن
    Text("نمط الخط", fontSize = 12.sp, color = Brand.Muted)
    val style = get("style")
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        FilterChip(style == null, { put("style", null) }, { Text("متصل", fontSize = 11.sp) })
        listOf(0 to "متقطع", 1 to "منقّط", 2 to "شرطة ونقطة", 3 to "متعرج", 4 to "متموّج", 5 to "خشن").forEach { (k, l) ->
            FilterChip(style?.optInt("style", -1) == k, { put("style", org.json.JSONObject().put("style", k).put("size", style?.optDouble("size", 16.0) ?: 16.0).put("gap", style?.optDouble("gap", 8.0) ?: 8.0)) }, { Text(l, fontSize = 11.sp) })
        }
    }
    style?.let { o ->
        LabeledSlider(if (o.optInt("style") >= 3) "طول الموجة" else "طول القطعة", o.optDouble("size", 16.0).toFloat(), 2f..80f, "${o.optInt("size")}") { put("style", o.put("size", it.toDouble())) }
        if (o.optInt("style") <= 2) LabeledSlider("الفراغ", o.optDouble("gap", 8.0).toFloat(), 1f..60f, "${o.optInt("gap")}") { put("style", o.put("gap", it.toDouble())) }
    }
    get("thickness")?.let { o -> LabeledSlider("مضاعف السُمك", o.optDouble("factor", 1.5).toFloat(), 0.2f..4f, "×%.1f".format(o.optDouble("factor", 1.5))) { put("thickness", o.put("factor", it.toDouble())) } }
    get("boil")?.let { o ->
        LabeledSlider("قوة الرجفة", o.optDouble("amount", 1.5).toFloat(), 0.3f..6f, "%.1f".format(o.optDouble("amount", 1.5))) { put("boil", o.put("amount", it.toDouble())) }
        LabeledSlider("تتغير كل", o.optInt("every", 2).toFloat(), 1f..6f, "${o.optInt("every", 2)} إطار") { put("boil", o.put("every", it.toInt())) }
    }
    get("taper")?.let { o -> LabeledSlider("طول الطرف الرفيع", o.optDouble("amount", 0.3).toFloat(), 0.05f..0.5f, "${(o.optDouble("amount", 0.3) * 100).toInt()}٪") { put("taper", o.put("amount", it.toDouble())) } }
}


/** شبكة الثني: قفص نقاط حول الرسمة؛ تسحب نقطة فتنثني الرسمة ويتسجل مفتاح بالإطار الحالي. */
@Composable
fun LatticeRow(st: WorkState, layerId: Long) {
    val has = remember(st.project.summary, layerId) { runCatching { st.project.call("lattice_points", org.json.JSONObject().put("layer", layerId).put("frame", st.frame), touch = false) != org.json.JSONObject.NULL }.getOrDefault(false) }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("الثني:", fontSize = 11.sp, color = Brand.Muted)
        if (!has) {
            AssistChip({ st.run { st.project.call("lattice_add", org.json.JSONObject().put("layer", layerId).put("frame", st.frame).put("cols", 3).put("rows", 3)); st.layerId = layerId; st.latticeEdit = true; st.message = "اسحب النقاط الحمرة: الرسمة تنثني ويتسجل مفتاح بالإطار ${st.frame + 1}" } }, { Text("شبكة 3×3", fontSize = 11.sp) })
            AssistChip({ st.run { st.project.call("lattice_add", org.json.JSONObject().put("layer", layerId).put("frame", st.frame).put("cols", 4).put("rows", 4)); st.layerId = layerId; st.latticeEdit = true } }, { Text("شبكة 4×4", fontSize = 11.sp) })
        } else {
            FilterChip(st.latticeEdit && st.layerId == layerId, { st.layerId = layerId; st.latticeEdit = !st.latticeEdit }, { Text("عدّل النقاط", fontSize = 11.sp) })
            AssistChip({ st.run { st.project.call("lattice_reset_key", org.json.JSONObject().put("layer", layerId).put("frame", st.frame)) } }, { Text("شيل مفتاح هالإطار", fontSize = 11.sp) })
            AssistChip({ st.run { st.project.call("lattice_clear", org.json.JSONObject().put("layer", layerId)); st.latticeEdit = false } }, { Text("شيل الشبكة", fontSize = 11.sp) })
        }
    }
}


/** تنظيف رسم ممسوح: صورة رسم بالقلم → طبقة خطوط فكتور فوقها (العتبة تحدد شكد غامق يُعتبر حبر). */
@Composable
fun CleanupRow(st: WorkState, layerId: Long) {
    var thr by remember { mutableStateOf(0.55f) }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("رسم ممسوح:", fontSize = 11.sp, color = Brand.Muted)
        AssistChip({
            st.run {
                val o = st.project.call("cleanup_scan", org.json.JSONObject().put("layer", layerId).put("threshold", thr.toDouble()).put("frame", st.frame).put("color", 0xFF1E1A22L)) as org.json.JSONObject
                st.layerId = o.optLong("layer"); st.message = "انعملت ${o.optInt("strokes")} خط نظيف بطبقة جديدة. تكدر تخفي الصورة الأصلية."
            }
        }, { Text("نظّفه لخطوط", fontSize = 11.sp) })
    }
    LabeledSlider("شكد غامق يعتبر حبر", thr, 0.2f..0.9f, "${(thr * 100).toInt()}٪") { thr = it }
}


private val fxNames = mapOf("shadow" to "ظل", "glow" to "توهج", "blur" to "ضبابية", "motion_blur" to "ضبابية حركة", "pixelate" to "بكسلة",
    "crystallize" to "تبلور", "posterize" to "ملصق", "lens_flare" to "وهج عدسة", "rainbow" to "قوس قزح", "wave" to "موجة", "noise" to "ضجيج",
    "chroma_key" to "شيل الأخضر", "adjust" to "ألوان")

/** محرر المؤثرات بالعقد: الرسمة ← عقدة ← عقدة ← الناتج. كل عقدة تنطفي أو تتحرك قبل/بعد أو تنشال؛ الترتيب يغيّر النتيجة. */
@Composable
fun NodeFxDialog(st: WorkState, layer: Long, fx0: List<org.json.JSONObject>, off0: List<Boolean>, onClose: () -> Unit) {
    var fx by remember { mutableStateOf(fx0) }
    var off by remember { mutableStateOf(fx0.indices.map { off0.getOrElse(it) { false } }) }
    var sel by remember { mutableStateOf(-1) }
    fun save(nf: List<org.json.JSONObject>, no: List<Boolean>) { fx = nf; off = no; st.setEffectChain(layer, nf, no) }
    fun swap(i: Int, j: Int) {
        if (j !in fx.indices) return
        val nf = fx.toMutableList(); val no = off.toMutableList()
        nf[i] = fx[j]; nf[j] = fx[i]; no[i] = off[j]; no[j] = off[i]; sel = j; save(nf, no)
    }
    com.risha.studio.ui.Dialog(onClose) {
        Surface(shape = RoundedCornerShape(18.dp), color = Color.White) {
            Column(Modifier.padding(14.dp).fillMaxWidth()) {
                Text("محرر العقد", fontWeight = FontWeight.Bold, fontSize = 16.sp, color = Brand.DeepPurple)
                Text("الصورة تمشي من الرسمة وتعبر كل عقدة بالترتيب. المس عقدة حتى تختارها.", fontSize = 11.sp, color = Brand.Muted)
                Spacer(Modifier.height(10.dp))
                val labels = listOf("الرسمة") + fx.map { fxNames[it.optString("kind")] ?: it.optString("kind") } + listOf("الناتج")
                androidx.compose.foundation.Canvas(Modifier.fillMaxWidth().height((labels.size * 46).dp).pointerInput(fx) {
                    detectTapGestures { p -> val i = (p.y / (46.dp.toPx())).toInt() - 1; sel = if (i in fx.indices) i else -1 }
                }) {
                    val rowH = 46.dp.toPx(); val bw = size.width * 0.62f; val x0 = (size.width - bw) / 2f; val bh = 32.dp.toPx()
                    val tp = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { textSize = 13.sp.toPx(); textAlign = android.graphics.Paint.Align.CENTER }
                    labels.forEachIndexed { k, name ->
                        val y = k * rowH + (rowH - bh) / 2f
                        val isNode = k in 1..fx.size; val i = k - 1
                        val muted = isNode && off.getOrElse(i) { false }
                        val fill = when { !isNode -> Color(0xFFEDE7F3); i == sel -> Color(0xFFFFE7A8); muted -> Color(0xFFF1F1F1); else -> Color(0xFFE4F4FF) }
                        drawRoundRect(fill, androidx.compose.ui.geometry.Offset(x0, y), androidx.compose.ui.geometry.Size(bw, bh), androidx.compose.ui.geometry.CornerRadius(12f, 12f))
                        drawRoundRect(if (i == sel && isNode) Color(0xFFF59E0B) else Color(0xFF9B2C7A), androidx.compose.ui.geometry.Offset(x0, y), androidx.compose.ui.geometry.Size(bw, bh),
                            androidx.compose.ui.geometry.CornerRadius(12f, 12f), style = androidx.compose.ui.graphics.drawscope.Stroke(2f, pathEffect = if (muted) androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(10f, 8f)) else null))
                        tp.color = if (muted) 0xFF9A9A9A.toInt() else 0xFF2B2333.toInt()
                        drawContext.canvas.nativeCanvas.drawText(com.risha.studio.ui.tr(if (muted) "$name (مطفية)" else name), size.width / 2f, y + bh / 2f + tp.textSize / 3f, tp)
                        if (k < labels.size - 1) {
                            val cx = size.width / 2f; val ay = y + bh; val by = (k + 1) * rowH + (rowH - bh) / 2f
                            drawLine(Color(0xFF9B2C7A), androidx.compose.ui.geometry.Offset(cx, ay), androidx.compose.ui.geometry.Offset(cx, by), 3f)
                            drawPath(androidx.compose.ui.graphics.Path().apply { moveTo(cx - 8f, by - 10f); lineTo(cx + 8f, by - 10f); lineTo(cx, by); close() }, Color(0xFF9B2C7A))
                        }
                    }
                }
                if (fx.isEmpty()) Text("ماكو مؤثرات بعد: ضيفها من «المؤثرات».", fontSize = 12.sp, color = Brand.Muted)
                if (sel in fx.indices) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    AssistChip({ swap(sel, sel - 1) }, { Text("↑ قبل", fontSize = 12.sp) }, enabled = sel > 0)
                    AssistChip({ swap(sel, sel + 1) }, { Text("↓ بعد", fontSize = 12.sp) }, enabled = sel < fx.size - 1)
                    FilterChip(!off[sel], { save(fx, off.toMutableList().also { it[sel] = !it[sel] }) }, { Text(if (off[sel]) "شغّلها" else "شغّالة", fontSize = 12.sp) })
                    AssistChip({ val i = sel; sel = -1; save(fx.filterIndexed { k, _ -> k != i }, off.filterIndexed { k, _ -> k != i }) }, { Text("شيلها", fontSize = 12.sp, color = Brand.RoosterRed) })
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { TextButton(onClose) { Text("تمام") } }
            }
        }
    }
}


/** الربط بخطاف: تختار خطاف من طبقة ثانية فهالطبقة تمشي ويا حركته من الإطار الحالي. */
@Composable
fun HookAttachRow(st: WorkState, layerId: Long) {
    val s = st.project.summary
    val info = remember(layerId, s, st.panelFrame) {
        runCatching {
            val mine = st.project.call("hooks", org.json.JSONObject().put("layer", layerId).put("frame", st.frame), touch = false) as org.json.JSONObject
            val to = mine.optJSONObject("hook_to")
            val others = s.layers.filter { it.id != layerId }.flatMap { l ->
                val h = (st.project.call("hooks", org.json.JSONObject().put("layer", l.id).put("frame", st.frame), touch = false) as org.json.JSONObject).getJSONArray("hooks")
                (0 until h.length()).map { Triple(l.id, h.getJSONObject(it).getLong("id"), "${l.name} · ${h.getJSONObject(it).getString("name")}") }
            }
            Pair(to, others)
        }.getOrNull()
    } ?: return
    val (to, others) = info
    if (to == null && others.isEmpty()) return
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Ic.Hook, Brand.DeepPurple, 16.dp)
        Text(if (to != null) "مربوطة بخطاف:" else "اربطها بخطاف:", fontSize = 11.sp, color = Brand.Muted)
        others.forEach { (lid, hid, name) ->
            val on = to != null && to.optLong("layer") == lid && to.optLong("hook") == hid
            FilterChip(on, { st.run {
                st.project.call("hook_attach", if (on) org.json.JSONObject().put("layer", layerId) else org.json.JSONObject().put("layer", layerId).put("to_layer", lid).put("hook", hid).put("frame", st.frame))
                st.message = if (on) "انفك الربط" else "صارت الطبقة تمشي ويا «$name» من الإطار ${st.frame + 1}"
            } }, { Text(name, fontSize = 11.sp) })
        }
    }
}

/** أنماط دمج الطبقات (نفس أسماء آيبس بينت وفوتوشوب). */
val BLEND_MODES = listOf(
    "normal" to "عادي", "multiply" to "ضرب", "screen" to "شاشة", "overlay" to "تراكب", "add" to "إضافة",
    "darken" to "تغميق", "lighten" to "تفتيح", "color_dodge" to "تفتيح لوني", "color_burn" to "حرق لوني",
    "hard_light" to "ضوء قوي", "soft_light" to "ضوء ناعم", "difference" to "فرق", "exclusion" to "استبعاد",
    "hue" to "تدرج اللون", "saturation" to "تشبّع", "color" to "لون", "luminosity" to "إضاءة",
)

/** خيارات الأداة (خصائص الفرشاة، العظمة، التحريك). */
@Composable
private fun ProProps(st: WorkState) = DarkPanel { Column(Modifier.fillMaxSize().background(Pro.Bar).border(width = 1.dp, color = Pro.Line).verticalScroll(rememberScrollState())) {
            Text(when (st.mode) { Mode.Draw -> "خصائص الأداة"; Mode.Rig -> "العظمة"; Mode.Animate -> "التحريك" }, fontWeight = FontWeight.Bold,
                color = Pro.Text, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().background(Pro.Bar2).padding(horizontal = 10.dp, vertical = 7.dp))
            if (st.mode == Mode.Draw) { if (st.tool in setOf(Tool.Bucket, Tool.Pen, Tool.Smooth, Tool.Magnet, Tool.Thicken, Tool.Thin, Tool.Cut, Tool.Smudge, Tool.Hook, Tool.HideEdge)) LineToolBar(st) else BrushBar(st) }
            if (st.mode == Mode.Rig) RigBar(st)
            if (st.mode != Mode.Draw) ControllerBar(st)
            if (st.mode != Mode.Draw) RigHint(st, Modifier.padding(8.dp))
} }
