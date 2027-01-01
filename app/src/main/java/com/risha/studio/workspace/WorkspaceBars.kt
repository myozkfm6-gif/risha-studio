package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.EngineError
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectDragGestures

/** ألوان مساحة العمل الداكنة بالعرضي (هوية ريشة على خلفية داكنة). */
object Ws {
    val Bg get() = Pro.Bg
    val Bar get() = Pro.Bar
    val Bar2 get() = Pro.Bar2
    val Stage get() = Pro.Stage
    val Btn get() = Pro.Selected
    val Text get() = Pro.Text
    val Dim get() = Pro.Dim
}

@Composable
private fun WBtn(icon: Ic?, label: String, selected: Boolean = false, enabled: Boolean = true, text: Boolean = false, accent: Color = Pro.Accent, hint: String? = null, onClick: () -> Unit) =
    ProTool(icon ?: Ic.Panel, label, selected, enabled, hint, onClick = onClick)

@Composable
private fun Sep() = ProSep()

/**
 * ثلاث أشرطة علوية بالوضع العرضي:
 * 1) المشروع والملف (رجوع، الاسم والرقم، تشغيل، تراجع، حفظ، تصدير، القائمة)
 * 2) الأوضاع والأدوات
 * 3) العرض والإضافة والحركات الجاهزة
 */
@Composable
fun WideBars(
    st: WorkState, saving: Boolean, number: Int, onBack: () -> Unit, onSave: () -> Unit, onExport: () -> Unit,
    panel: String?, setPanel: (String?) -> Unit, onInfo: (String) -> Unit, onPresets: () -> Unit, onBuild: () -> Unit,
) {
    val s = st.project.summary
    fun toggle(p: String) = setPanel(if (panel == p) null else p)
    var menu by remember { mutableStateOf(false) }
    var addMenu by remember { mutableStateOf(false) }
    var clearAsk by remember { mutableStateOf(false) }
    val imagePicker = rememberImageLayerPicker(st)
    val refPicker = rememberImageLayerPicker(st, 0.5f)
    val stopMotion = rememberStopMotionCamera(st)
    val audioPicker = rememberAudioPicker(st)
    // ── الشريط 1 ──
    Row(Modifier.fillMaxWidth().height(50.dp).background(Ws.Bar).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        WBtn(Ic.Back, "رجوع", onClick = onBack)
        Box(Modifier.padding(horizontal = 6.dp)) { com.risha.studio.ui.BlinkingR(28.dp, dark = true) }
        Column(Modifier.widthIn(max = 220.dp)) {
            Text(s.name, color = Ws.Text, fontWeight = FontWeight.ExtraBold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("مشروع رقم $number · " + if (saving) "جارٍ الحفظ…" else if (s.dirty) "غير محفوظ" else "محفوظ ✓", color = Ws.Dim, fontSize = 10.sp, maxLines = 1)
        }
        Spacer(Modifier.weight(1f))
        val orientCtx = androidx.compose.ui.platform.LocalContext.current
        WBtn(Ic.Turn, com.risha.studio.ui.Orient.label(orientCtx), com.risha.studio.ui.Orient.portrait(orientCtx), text = true, accent = Color(0xFF16B8C8)) { com.risha.studio.ui.Orient.toggle(orientCtx) }
        WBtn(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل", selected = true, text = true, accent = Color(0xFF2FA35A)) { st.playing = !st.playing }
        Sep()
        WBtn(Ic.Undo, "تراجع", enabled = s.canUndo) { st.run { st.project.undo() }; st.refreshBox() }
        WBtn(Ic.Redo, "إعادة", enabled = s.canRedo) { st.run { st.project.redo() }; st.refreshBox() }
        WBtn(Ic.Search, "ابحث عن أمر") { st.searchOpen = true }
        if (st.searchOpen) CommandSearchDialog(st, onExport, onSave) { st.searchOpen = false }
        ScreenshotButton(st, wideBar = true)
        WBtn(Ic.Save, "حفظ", onClick = onSave)
        WBtn(Ic.Export, "تصدير", text = true, onClick = onExport)
        Box {
            WBtn(Ic.More, "القائمة", text = true) { menu = true }
            DropdownMenu(menu, { menu = false }) {
                listOf("settings" to "الإعدادات", "about" to "من نحن", "policy" to "سياسة الاستخدام", "privacy" to "الخصوصية", "licenses" to "التراخيص والمصادر", "shortcuts" to "دليل الاستخدام")
                    .forEach { (k, v) -> DropdownMenuItem({ Text(v) }, { menu = false; onInfo(k) }) }
            }
        }
    }
    // ── الشريط 2: الأوضاع والأدوات ──
    Row(Modifier.fillMaxWidth().height(50.dp).background(Ws.Bar2).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Mode.entries.forEach { m ->
            WBtn(when (m) { Mode.Draw -> Ic.Brush; Mode.Rig -> Ic.Bone; Mode.Animate -> Ic.Film }, m.label, st.mode == m, text = true, accent = Color(0xFF4F7CFF)) { st.mode = m }
        }
        Sep()
        when (st.mode) {
            Mode.Draw -> {
                // الأكثر استعمالاً يبقى ظاهر، والباقي أقسام متشابهة
                listOf(Tool.Brush, Tool.Eraser, Tool.Select).forEach { t -> WBtn(toolIcon(t), t.label, st.tool == t) { st.tool = t } }
                fun act(t: Tool) = Act(toolIcon(t), t.label, st.tool == t) { st.tool = t }
                val shapes = listOf(Tool.Line, Tool.Rect, Tool.Ellipse, Tool.Text)
                val color = listOf(Tool.Fill, Tool.Bucket, Tool.Picker)
                val edit = listOf(Tool.Pen, Tool.Smooth, Tool.Magnet, Tool.Thicken, Tool.Thin, Tool.Cut, Tool.Smudge, Tool.Hook, Tool.HideEdge)
                val rest = Tool.entries - (shapes + color + edit + listOf(Tool.Brush, Tool.Eraser, Tool.Select)).toSet()
                ToolGroup(Ic.Shapes, "أشكال ونص", shapes.map(::act))
                ToolGroup(Ic.Fill, "تعبئة ولون", color.map(::act) + Act(Ic.Palette, "الألوان", panel == "color") { toggle("color") })
                ToolGroup(Ic.Nodes, "تعديل الخطوط", edit.map(::act))
                WBtn(Ic.Wand, "تنظيف الرسومات", text = true) { st.playing = false; st.cleanToolsOpen = true }
                if (rest.isNotEmpty()) ToolGroup(Ic.More, "أدوات ثانية", rest.map(::act))
            }
            Mode.Rig -> {
                WBtn(Ic.Plus, "إضافة عظمة", st.rigTool == RigTool.Add, text = true) { st.rigTool = RigTool.Add }
                WBtn(Ic.Move, "تحريك عظمة", st.rigTool == RigTool.Pose, text = true) { st.rigTool = RigTool.Pose }
                ToolGroup(Ic.Wand, "بناء وربط", listOf(Act(Ic.Wand, "بناء تلقائي", onClick = onBuild), Act(Ic.Link, "ربط تلقائي") { st.autoBind() },
                    Act(Ic.Weights, "أوزان تلقائية") { st.autoWeight() }, Act(Ic.Joystick, "ترتيب العصي", st.ctlEdit) { st.ctlEdit = !st.ctlEdit }))
            }
            Mode.Animate -> {
                PoseMode.entries.forEach { m ->
                    WBtn(when (m) { PoseMode.Rotate -> Ic.Rig; PoseMode.Ik -> Ic.Ik; PoseMode.Move -> Ic.Move }, m.label, st.poseMode == m, text = true) { st.poseMode = m }
                }
                EasingMenu(st) { open -> WBtn(Ic.MotionPath, "التنعيم", text = true, onClick = open) }
                KeyingMenu(st) { open -> WBtn(Ic.Key, "شنو يتسجّل", text = true, onClick = open) }
                val track = rememberVideoTracker(st)
                ToolGroup(Ic.Key, "المفاتيح", listOf(Act(Ic.Trash, "حذف المفاتيح") { st.clearKeys() }, Act(Ic.Track, "تتبّع فيديو") { track() }, Act(Ic.Turn, "تكرار") { st.toggleCycle() }))
            }
        }
        Sep()
        WBtn(Ic.Cursor, "ماوس متحرك", com.risha.studio.ui.VirtualMouse.on, text = true) { com.risha.studio.ui.VirtualMouse.toggle() }
        WBtn(Ic.Panel, "أدوات الاستوديو", text = true) { st.playing = false; st.studioTools = true }
        WBtn(Ic.Plus, "ميزات إضافية", text = true, selected = true, accent = Color(0xFF16A085)) { st.playing = false; st.moreOpen = true }
        WBtn(Ic.Film, "تحريك وإنتاج", text = true, selected = true, accent = Color(0xFF7E57C2)) { st.playing = false; st.production = true }
        if (s.bones.isNotEmpty()) WBtn(Ic.Joystick, "حركة حرة", text = true, selected = true, accent = Color(0xFFE0457B)) { st.freeMotion = true }
        WBtn(Ic.Layers, "الطبقات", panel == "layers", text = true) { toggle("layers") }
        ToolGroup(Ic.Character, "الشخصية", listOf(Act(Ic.Tree, "الهيكل", panel == "skeleton") { toggle("skeleton") }, Act(Ic.Character, "فهم الشخصية", panel == "character") { toggle("character") },
            Act(Ic.Turn, "الاتجاهات", panel == "views") { toggle("views") }, Act(Ic.Turn, "لفّة 360") { st.turnOpen = true }, Act(Ic.Wand, "رسمتك تتحرك") { st.drawingOpen = true }) +
            (if (s.bones.isNotEmpty()) listOf(Act(Ic.Bone, "مصلّح المفاصل") { st.jointsOpen = true }) else emptyList()))
        ToolGroup(Ic.Panel, "لوحات", listOf(Act(Ic.Wind, "الفيزياء", panel == "fx") { toggle("fx") }, Act(Ic.Palette, "الألوان", panel == "color") { toggle("color") },
            Act(Ic.Music, "الصوت", panel == "audio") { toggle("audio") }))
    }
    // ── الشريط 3: العرض ──
    Row(Modifier.fillMaxWidth().height(50.dp).background(Ws.Bar).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        WBtn(Ic.Spark, "ميزات ريشة", panel == "plus", text = true) { toggle("plus") }
        WBtn(Ic.Settings, "أدوات متقدمة", text = true) { st.playing = false; st.advancedOpen = true }
        WBtn(Ic.Spark, "حركات جاهزة", text = true, selected = true, onClick = onPresets)
        WBtn(Ic.Film, "المخرج", text = true, selected = true, accent = Color(0xFFF08A24)) { st.stage = Stage.Move }
        if (s.bones.isNotEmpty()) WBtn(Ic.Bone, "مصلّح المفاصل", text = true) { st.jointsOpen = true }
        if (s.bones.isNotEmpty()) WBtn(Ic.LiveStage, "نقل حي", text = true, selected = true, accent = Color(0xFF1E88E5)) { st.liveStage = true }
        if (s.bones.isNotEmpty()) WBtn(Ic.Camera, "حرّكها بوجهك وجسمك", text = true, selected = true, accent = Color(0xFFE0457B)) { st.perform = "cam" }
        if (s.bones.isNotEmpty()) WBtn(Ic.Video, "حركة من فيديو", text = true, selected = true, accent = Color(0xFF2E8B57)) { st.perform = "video" }
        if (s.bones.isNotEmpty()) WBtn(Ic.Mic, "حرّك فمها بصوتك", text = true, selected = true, accent = Color(0xFF8A5CF6)) { st.perform = "mic" }
        if (s.bones.isNotEmpty()) WBtn(Ic.Speak, "خلّيها تحچي", text = true, selected = true, accent = Color(0xFF16B8C8)) { st.speakOpen = true }
        if (s.bones.isNotEmpty()) WBtn(Ic.Face, "تعابير", text = true, selected = true) { st.faceOpen = true }
        Box {
            WBtn(Ic.Plus, "إضافة", text = true) { addMenu = true }
            DropdownMenu(addMenu, { addMenu = false }) {
                DropdownMenuItem({ Text("طبقة رسم") }, { addMenu = false; st.addLayer() })
                DropdownMenuItem({ Text("شخصية (مخزن شخصياتي، مشروع، مثال)…") }, { addMenu = false; st.castOpen = true })
                DropdownMenuItem({ Text("صورة من المعرض") }, { addMenu = false; imagePicker() })
                DropdownMenuItem({ Text("صورة مرجع شفافة (ارسم فوقها)") }, { addMenu = false; refPicker() })
                DropdownMenuItem({ Text("لقطة كاميرا (إيقاف الحركة)") }, { addMenu = false; stopMotion() })
                DropdownMenuItem({ Text("صوت (يبدي من هذا الإطار)") }, { addMenu = false; audioPicker() })
                DropdownMenuItem({ Text("خلية رسم بهذا الإطار") }, { addMenu = false; st.newCell(false) })
                DropdownMenuItem({ Text("رسومات وسيطة (كل إطار)") }, { addMenu = false; st.inbetween(1) })
                DropdownMenuItem({ Text("رسومات وسيطة (كل إطارين)") }, { addMenu = false; st.inbetween(2) })
                DropdownMenuItem({ Text("مساعد المسافات…") }, { addMenu = false; st.spacingOpen = true })
                DropdownMenuItem({ Text("مرجع ثلاثي الأبعاد (مانيكان، راس...)…") }, { addMenu = false; st.ref3dOpen = true })
                DropdownMenuItem({ Text(if (st.macroSteps != null) "● الماكرو (جاري التسجيل)…" else "الماكرو…") }, { addMenu = false; st.macroOpen = true })
                DropdownMenuItem({ Text("خطوط تركيز نحو الوسط") }, { addMenu = false; st.speedLines("radial") })
                DropdownMenuItem({ Text("خطوط سرعة أفقية") }, { addMenu = false; st.speedLines("parallel") })
                DropdownMenuItem({ Text("الرسمات على الواحد") }, { addMenu = false; st.retime(1) })
                DropdownMenuItem({ Text("الرسمات على الاثنين") }, { addMenu = false; st.retime(2) })
                DropdownMenuItem({ Text("الرسمات على الثلاثة") }, { addMenu = false; st.retime(3) })
                DropdownMenuItem({ Text("ذهاب وإياب (ترجع بالعكس)") }, { addMenu = false; st.pingPong() })
                DropdownMenuItem({ Text("عصا تحكم للعظمة المختارة") }, { addMenu = false; st.selBone?.let { st.addControllerFor(it) } ?: run { st.message = "اختر عظمة أولاً" } })
                DropdownMenuItem({ Text("توليد كل العصي") }, { addMenu = false; st.rigOp("generate_controllers", JSONObject()) { "انضافت ${(it as JSONObject).getInt("added")} عصا" } })
                DropdownMenuItem({ Text("عصي تحكم كاملة لكل العظام (يسار، 3 أقسام)", color = Color(0xFF16B8C8), fontWeight = FontWeight.Bold) }, {
                    addMenu = false; st.generateBoneSticks()
                })
                if (st.boneSticksCount() > 0) DropdownMenuItem({ Text("شيل عصي العظام") }, { addMenu = false; st.rigOp("remove_bone_sticks", JSONObject()) { "انشالت ${(it as JSONObject).getInt("removed")} عصا" } })
                // ── قسم حذف وإضافة إطار ──
                HorizontalDivider()
                Text("حذف وإضافة إطار", Modifier.padding(horizontal = 12.dp, vertical = 4.dp), fontSize = 12.sp, fontWeight = FontWeight.Bold, color = Brand.SunnyOrange)
                DropdownMenuItem({ Text("إضافة إطار هنا (إذا مو موجود)") }, { addMenu = false; st.addFrameIfMissing() })
                DropdownMenuItem({ Text("حذف كل الإطارات", color = Brand.RoosterRed) }, { addMenu = false; clearAsk = true })
            }
        }
        if (clearAsk) com.risha.studio.ui.ConfirmDialog("حذف كل الإطارات؟",
            "كل الإطارات تنحذف (حتى لو أكثر من 1000) والمشهد يصير إطار واحد: كل مفاتيح الحركة تنمسح، وكل طبقة تبقى برسمتها الأولى بس. تكدر ترجع كلشي بزر التراجع مرة وحدة.",
            "حذف الكل", onDismiss = { clearAsk = false }) { clearAsk = false; st.clearAllFrames() }
        Sep()
        // العظام وألوانها والعصي يم «تعابير» و«إضافة» حتى تنوصل بدون تمرير لآخر الشريط
        BoneButtons(st) { icon, label, on, click -> WBtn(icon, label, on, onClick = click) }
        WBtn(Ic.Eye, "تحكم العيون") { runCatching { st.lookAt(null, null, null); st.showBones = true }.onFailure { st.message = it.message ?: "ماكو عيون" } }
        WBtn(Ic.Joystick, "العصي", st.showControllers) { st.showControllers = !st.showControllers }
        Sep()
        // العرض: كل ميزة بزرها (بدون مجموعة)
        WBtn(Ic.Grid, "الشبكة", st.showGrid) { st.showGrid = !st.showGrid }
        WBtn(Ic.Flip, "قلب العرض", st.view.flipped) { st.toggleFlipView() }
        WBtn(Ic.FlipV, "قلب الطول", st.view.flippedV) { st.toggleFlipViewV() }
        WBtn(Ic.Gray, "رمادي", st.grayView) { st.grayView = !st.grayView }
        WBtn(Ic.Onion, "بصل", st.onion) { st.onion = !st.onion }
        WBtn(Ic.Eye, "طاولة ضوئية", st.lightTable) { st.lightTable = !st.lightTable; if (st.lightTable) st.mode = Mode.Draw; st.touch() }
        WBtn(Ic.Panel, "الخصائص", st.sidePanel) { st.sidePanel = !st.sidePanel }
        Sep()
        ToolGroup(Ic.MotionPath, "الحركة", listOf(Act(Ic.MotionPath, "المسارات", st.showPaths) { st.showPaths = !st.showPaths }, Act(Ic.MotionPath, "ارسم مسار", st.pathDraw != null) { st.startPathDraw() },
            Act(Ic.Bone, "قفل القدمين") { st.rigOp("lock_feet", org.json.JSONObject()) { (it as org.json.JSONObject).let { r -> "انقفلت القدم الواقفة (${r.getInt("planted")} وقفة). الزحلقة من ${r.getDouble("before").toInt()} إلى ${r.getDouble("after").toInt()} بكسل" } } },
            Act(Ic.Wind, "ثقل الأطراف") { st.rigOp("limb_weight", org.json.JSONObject()) { val n = (it as org.json.JSONObject).getInt("added"); if (n > 0) "السواعد والراس صارت تتأخر شوية ورا الجسم ($n عظمة). «تراجع» يشيلها" else "ماكو ساعد أو راس أضيفله ثقل" } }))
        Sep()
        WBtn(Ic.Zoom, "${(st.view.scale * 100).roundToInt()}٪", text = true) { st.viewInit = false; st.touch() }
        Box(Modifier.padding(horizontal = 6.dp).size(24.dp).clip(RoundedCornerShape(3.dp)).background(Color(st.color)).border(1.dp, Pro.Line, RoundedCornerShape(3.dp))
            .clickable { toggle("color") })
    }
}

/** شخصيات المشهد إذا أكثر من وحدة: (رقمها للمحرك، اسمها ونوعها). مشهد بشخصية وحدة = فاضي. */
fun sceneCharacters(p: com.risha.studio.engine.Project): List<Pair<String, String>> = runCatching {
    val a = p.query("characters", JSONObject()) as JSONArray
    // الظاهرة أولاً: كلب بثمان زوايا، الي تشوفها على اللوحة هي المختارة تلقائياً
    (0 until a.length()).map(a::getJSONObject).sortedByDescending { it.optBoolean("visible", true) }.map { o ->
        val roles = o.getJSONArray("roles").let { r -> (0 until r.length()).map(r::getString) }
        val kind = if (roles.any { it.startsWith("back_leg") || it.startsWith("front_leg") }) "حيوان" else "شخص"
        o.getInt("index").toString() to "${o.getInt("index")}. ${o.getString("name")} ($kind${if (o.optBoolean("visible", true)) "" else "، مخفية"})"
    }
}.getOrDefault(emptyList())

/** آخر إطار بيه مفتاح عظمة (صفر = ماكو حركة). */
fun lastMotionFrame(p: com.risha.studio.engine.Project): Int = p.summary.tracks.filter { it.targetType == "bone" }.maxOfOrNull { t -> t.keys.maxOfOrNull { it.toInt() } ?: 0 } ?: 0

/** نافذة الحركات الجاهزة: تختار الحركة والمدة والاتجاه، وتنكتب مفاتيح حقيقية على العظام. */
@Composable
fun PresetDialog(st: WorkState, onDismiss: () -> Unit) {
    val list = remember { runCatching { st.project.query("presets", JSONObject()) as JSONArray }.getOrNull()?.let { a -> (0 until a.length()).map { a.getJSONObject(it).let { o -> o.getString("id") to o.getString("name") } } } ?: emptyList() }
    val s = st.project.summary
    var sel by remember { mutableStateOf(list.firstOrNull()?.first ?: "walk") }
    var seconds by remember { mutableStateOf(((s.frames) / s.fps.coerceAtLeast(1).toFloat()).roundToInt().coerceAtLeast(1).toString()) }
    var across by remember { mutableStateOf(true) }
    var dir by remember { mutableIntStateOf(0) }
    var strength by remember { mutableFloatStateOf(1f) }
    // مشهد بيه أكثر من شخصية (علي بابا والحمار): تختار منو يتحرك
    // تنقرا بالخلفية: المشهد الثقيل ما يعلّق النافذة
    val cast by produceState(emptyList<Pair<String, String>>()) { value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { sceneCharacters(st.project) } }
    var picked by remember { mutableStateOf<String?>(null) }
    val who = picked ?: cast.firstOrNull()?.first
    // منين تبدي: حتى تتسلسل الحركات (مشي وبعده تلويح)
    val last = remember { lastMotionFrame(st.project) }
    var start by remember { mutableIntStateOf(if (last > 0 && st.motionAdded) 2 else 0) }
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = onDismiss, title = { Text("حركات جاهزة بالعظام") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            if (cast.isNotEmpty()) {
                Text("منو يتحرك؟", fontSize = 13.sp)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    cast.forEach { (k, v) -> FilterChip(who == k, { picked = k }, { Text(v, fontSize = 12.sp) }) }
                }
            }
            list.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { row.forEach { (k, v) -> FilterChip(sel == k, { sel = k }, { Text(v, fontSize = 12.sp) }) } }
            }
            Text("منين تبدي؟", fontSize = 13.sp)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                (listOf(0 to "من البداية", 1 to "من الإطار الحالي (${st.frame + 1})") + if (last > 0) listOf(2 to "بعد آخر حركة") else emptyList())
                    .forEach { (k, v) -> FilterChip(start == k, { start = k }, { Text(v, fontSize = 12.sp) }) }
            }
            OutlinedTextField(seconds, { seconds = it.filter(Char::isDigit).take(3) }, label = { Text("المدة بالثواني") }, singleLine = true)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(0 to "باتجاه الوجه", 1 to "يمين", -1 to "يسار").forEach { (k, v) -> FilterChip(dir == k, { dir = k }, { Text(v, fontSize = 12.sp) }) }
            }
            if (sel == "walk" || sel == "run") Row(verticalAlignment = Alignment.CenterVertically) {
                Text("يعبر اللوحة من البداية للنهاية", fontSize = 13.sp, modifier = Modifier.weight(1f)); Switch(across, { across = it })
            }
            LabeledSlider("الشدة", strength, 0.3f..1.8f, "${(strength * 100).roundToInt()}٪") { strength = it }
            Text("الحركة تكتب مفاتيح على العظام (تكدر تعدلها أو تتراجع عنها). إذا الشخصية ما بيها عظام ابنِ الهيكل أولاً.", fontSize = 11.sp, color = Brand.Muted)
        }
    }, confirmButton = {
        TextButton({
            val secs = seconds.toIntOrNull()?.coerceIn(1, 600) ?: 2
            st.run {
                val from = when (start) { 1 -> st.frame; 2 -> last + 1; else -> 0 }
                // المشروع يطول إذا لازم، وما يقصر على حركة موجودة بعدها
                val frames = maxOf(from + secs * s.fps, last + 1, if (from > 0) s.frames else 0)
                st.project.begin()
                try {
                    if (frames != s.frames) st.project.exec(cmd("set_doc", "frames" to frames))
                    val r = st.project.call("apply_preset", obj("name" to sel, "from" to from, "to" to from + secs * s.fps - 1, "across" to across, "direction" to dir, "strength" to strength.toDouble(), "who" to (who ?: ""))) as JSONObject
                    st.project.commit()
                    val w = r.getJSONArray("warnings")
                    st.message = "تمت الحركة: ${r.getInt("keys")} مفتاح على ${r.getInt("bones")} عظمة خلال $secs ثانية." + (0 until w.length()).joinToString("") { "\n⚠ " + w.getString(it) }
                    st.mode = Mode.Animate; st.frame = from; st.motionAdded = true
                } catch (e: EngineError) { st.project.rollback(); throw e }
            }
            onDismiss()
        }) { Text("تطبيق") }
    }, dismissButton = { TextButton(onDismiss) { Text("إلغاء") } })
}

/** يفتح معرض الجوال ويضيف الصورة المختارة كطبقة. */
@Composable
fun rememberImageLayerPicker(st: WorkState, opacity: Float = 1f): () -> Unit {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var picked by remember { mutableStateOf<android.graphics.Bitmap?>(null) }
    var alpha by remember { mutableFloatStateOf(opacity) }
    val launcher = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) scope.launch {
            val bmp = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching { ctx.contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it) } }.getOrNull()
            }
            if (bmp == null) st.message = "ما كدرت أقرا الصورة" else { picked = bmp; alpha = opacity }
        }
    }
    // بعد الاختيار: تختار الشفافية بنفسك وتشوفها قبل ما تنضاف
    picked?.let { bmp ->
        androidx.compose.material3.AlertDialog({ picked = null }, title = { Text("إضافة الصورة") }, text = {
            Column {
                Box(Modifier.fillMaxWidth().height(160.dp).clip(RoundedCornerShape(12.dp)).background(Color.White), contentAlignment = Alignment.Center) {
                    androidx.compose.foundation.Image(remember(bmp) { bmp.asImageBitmap() }, null, Modifier.fillMaxSize(), alpha = alpha)
                }
                Text("الشفافية: ${(alpha * 100).toInt()}٪", fontSize = 13.sp, modifier = Modifier.padding(top = 8.dp))
                androidx.compose.material3.Slider(alpha, { alpha = it }, valueRange = 0.05f..1f)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(0.25f, 0.5f, 0.75f, 1f).forEach { v -> AssistChip({ alpha = v }, { Text("${(v * 100).toInt()}٪", fontSize = 11.sp) }) }
                }
                Text(if (alpha < 1f) "تنضاف كصورة مرجع وفوقها طبقة رسم جديدة" else "تنضاف كطبقة صورة عادية", fontSize = 11.sp, color = Brand.Muted)
            }
        }, confirmButton = {
            TextButton({ picked = null; st.addImageLayer((if (alpha < 1f) "مرجع " else "صورة ") + "${st.project.summary.layers.size + 1}", bmp, alpha) }) { Text("إضافة") }
        }, dismissButton = { TextButton({ picked = null }) { Text("إلغاء") } })
    }
    return { launcher.launch(androidx.activity.result.PickVisualMediaRequest(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly)) }
}

/** إيقاف الحركة: يفتح كاميرا الجوال، والصورة تنحط بالإطار الحالي (بدون صلاحية كاميرا: تطبيق الكاميرا هو الي يصوّر). */
@Composable
fun rememberStopMotionCamera(st: WorkState): () -> Unit {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    val file = remember { java.io.File(ctx.cacheDir, "share").apply { mkdirs() }.resolve("stopmotion.jpg") }
    val uri = remember { androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", file) }
    val launcher = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.TakePicture()) { ok ->
        if (ok) scope.launch {
            val bmp = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching {
                val o = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }; android.graphics.BitmapFactory.decodeFile(file.path, o)
                var ss = 1; while (maxOf(o.outWidth, o.outHeight) / ss > 2400) ss *= 2
                val b = android.graphics.BitmapFactory.decodeFile(file.path, android.graphics.BitmapFactory.Options().apply { inSampleSize = ss }) ?: return@runCatching null
                val rot = when (android.media.ExifInterface(file.path).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f }
                if (rot == 0f) b else android.graphics.Bitmap.createBitmap(b, 0, 0, b.width, b.height, android.graphics.Matrix().apply { postRotate(rot) }, true)
            }.getOrNull() }
            if (bmp == null) st.message = "ما كدرت أقرا الصورة" else st.addStopMotionFrame(bmp)
        }
    }
    return { runCatching { launcher.launch(uri) }.onFailure { st.message = "ماكو تطبيق كاميرا بالجوال" } }
}

/** يختار ملف صوت من الجوال ويضيفه للمشروع يبدي من الإطار الحالي. */
@Composable
fun rememberAudioPicker(st: WorkState, missing: Pair<String, Float>? = null): () -> Unit {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    val launcher = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            val r = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching {
                    val bytes = ctx.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
                    if (bytes.size > 60 * 1024 * 1024) throw IllegalArgumentException("الملف أكبر من 60 ميغا")
                    val name = ctx.contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(c.getColumnIndexOrThrow(android.provider.OpenableColumns.DISPLAY_NAME)) else null } ?: "صوت"
                    Triple(name, ctx.contentResolver.getType(uri) ?: "audio/*", bytes)
                }
            }
            r.onSuccess { (n, m, b) ->
                val start = missing?.second ?: st.frame.toFloat()
                st.run {
                    com.risha.studio.export.AudioMix.add(st.project, n, m, b, start)
                    if (missing != null) st.project.call("resolve_missing_audio", org.json.JSONObject().put("name", missing.first))
                }
                st.audioRev++; st.message = "انضاف الصوت «$n» يبدي من الإطار ${start.roundToInt() + 1}"
            }
             .onFailure { st.message = "ما كدرت أضيف الصوت: ${it.message}" }
        }
    }
    return { launcher.launch(arrayOf("audio/*")) }
}

/** صوت يحتاجه الملف المستورد وما كان وياه (مثل ملف موهو يشير لـ mp3 بحاسبة صاحبه): نطلب من المستخدم يختاره. */
@Composable
fun MissingAudioCard(st: WorkState, m: Pair<String, Float>) {
    val pick = rememberAudioPicker(st, m)
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(Color(0xFFFFE9D6)).padding(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text("صوت ناقص: ${m.first}", fontWeight = FontWeight.Bold, color = Brand.DeepPurple, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text("الملف المستورد يحتاج هالصوت بس الصوت ما كان داخل الملف (كان بحاسبة صاحب المشروع). اختاره من جوالك ويتحط بمكانه (إطار ${m.second.roundToInt() + 1}).", fontSize = 12.sp, color = Brand.Muted)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AssistChip({ pick() }, { Text("اختار الصوت") })
            AssistChip({ st.run { st.project.call("resolve_missing_audio", org.json.JSONObject().put("name", m.first)) }; st.audioRev++ }, { Text("تجاهل") })
        }
    }
}

/** لوحة الصوت: المقاطع، البداية، مستوى الصوت، كتم، حذف. */
@Composable
fun AudioPanelContent(st: WorkState) {
    val pick = rememberAudioPicker(st)
    val clips = remember(st.audioRev, st.project.revision) { com.risha.studio.export.AudioMix.clips(st.project) }
    val fps = st.project.summary.fps.coerceAtLeast(1)
    fun update(c: com.risha.studio.export.AudioClip?) {
        val list = if (c == null) clips else clips.map { if (it.id == c.id) c else it }
        st.run { com.risha.studio.export.AudioMix.set(st.project, list) }; st.audioRev++
    }
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AssistChip({ pick() }, { Text("إضافة صوت من الجوال") })
            VoiceRecordChip(st)
        }
        val missing = remember(st.audioRev, st.project.revision) {
            (st.project.query("missing_audio", org.json.JSONObject()) as? org.json.JSONArray)?.let { a -> (0 until a.length()).map { a.getJSONObject(it).let { o -> o.getString("name") to o.optDouble("start", 0.0).toFloat() } } } ?: emptyList()
        }
        missing.forEach { m -> MissingAudioCard(st, m) }
        if (clips.isEmpty()) Text("ماكو صوت بالمشروع. الصوت ينحفظ داخل ملف المشروع ويطلع ويا تصدير MP4.", fontSize = 12.sp, color = Brand.Muted)
        clips.forEach { c ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(Brand.Cream).padding(8.dp)) {
                Text(c.name, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis, color = Brand.DeepPurple)
                Text("يبدي: إطار ${c.start.roundToInt() + 1} (${"%.2f".format(c.start / fps)} ث)", fontSize = 12.sp, color = Brand.Muted)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    AssistChip({ update(c.copy(start = st.frame.toFloat())) }, { Text("يبدي من هنا") })
                    AssistChip({ update(c.copy(muted = !c.muted)) }, { Text(if (c.muted) "شغّل" else "كتم") })
                    AssistChip({ st.run { com.risha.studio.export.AudioMix.set(st.project, clips.filter { it.id != c.id }) }; st.audioRev++ }, { Text("حذف") })
                }
                val ctx = androidx.compose.ui.platform.LocalContext.current
                val env by produceState<FloatArray?>(null, c.asset, c.trim) {
                    value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching { com.risha.studio.export.AudioMix.clipEnvelope(ctx, st.project, c) }.getOrNull() }
                }
                env?.let { e -> androidx.compose.foundation.Canvas(Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(6.dp)).background(Color(0xFF2B2333))) {
                    val n = e.size.coerceAtLeast(1); val w = size.width / n
                    for (i in e.indices) { val h = e[i] * size.height * 0.9f; drawRect(Color(0xFFE8933A), androidx.compose.ui.geometry.Offset(i * w, (size.height - h) / 2), androidx.compose.ui.geometry.Size(w.coerceAtLeast(1f), h.coerceAtLeast(1f))) }
                    val ph = (st.frame - c.start) / n * size.width
                    if (ph in 0f..size.width) drawLine(Color.White, androidx.compose.ui.geometry.Offset(ph, 0f), androidx.compose.ui.geometry.Offset(ph, size.height), 2f)
                } }
                var cleaning by remember { mutableStateOf(false) }
                val scope = rememberCoroutineScope()
                AssistChip({
                    cleaning = true
                    scope.launch {
                        val r = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { runCatching { com.risha.studio.export.AudioMix.denoise(ctx, st.project, c) } }
                        cleaning = false; st.touch(); st.audioRev++
                        st.message = r.exceptionOrNull()?.let { "ما گدرت أنظف: ${it.message}" } ?: "تنظف الصوت. إذا ما عجبك اضغط «تراجع»"
                    }
                }, { Text(if (cleaning) "أنظّف…" else "نظّف الضوضاء") }, enabled = !cleaning)
                AssistChip({
                    val bone = st.selBone; val layer = st.layer?.takeIf { it.kind == "image" }?.id
                    if (bone == null && layer == null) st.run { val n = com.risha.studio.export.AudioMix.lipsyncMouths(ctx, st.project, c); st.message = "انعملت مزامنة الفم من الصوت: $n شكل" }
                    else st.run { val n = com.risha.studio.export.AudioMix.lipsync(ctx, st.project, c, bone, layer); st.message = "انعملت مزامنة الفم: $n مفتاح" }
                }, { Text("مزامنة الفم ويا هالصوت") })
                AssistChip({ st.speakOpen = true }, { Text("مزامنة أدق: اكتب الكلام المسجل") })
                Text("مستوى الصوت ${(c.volume * 100).roundToInt()}٪", fontSize = 12.sp, color = Brand.Muted)
                var v by remember(c.id, c.volume) { mutableStateOf(c.volume) }
                Slider(v, { v = it }, valueRange = 0f..2f, onValueChangeFinished = { update(c.copy(volume = v)) })
                Text("قصّ البداية ${"%.1f".format(c.trim)} ث", fontSize = 12.sp, color = Brand.Muted)
                var t by remember(c.id, c.trim) { mutableStateOf(c.trim) }
                Slider(t, { t = it }, valueRange = 0f..30f, onValueChangeFinished = { update(c.copy(trim = t)) })
            }
        }
    }
}

fun toolIcon(t: Tool): Ic = when (t) {
    Tool.Brush -> Ic.Brush; Tool.Eraser -> Ic.Eraser; Tool.Fill -> Ic.Fill; Tool.Line -> Ic.Line; Tool.Rect -> Ic.Rect
    Tool.Ellipse -> Ic.Ellipse; Tool.Select -> Ic.Lasso; Tool.Picker -> Ic.Eyedropper
    Tool.Bucket -> Ic.Bucket; Tool.Text -> Ic.Shapes; Tool.Smooth -> Ic.Iron; Tool.Magnet -> Ic.Magnet; Tool.Thicken -> Ic.Thick; Tool.Thin -> Ic.Thin; Tool.Cut -> Ic.Scissors; Tool.Smudge -> Ic.Finger; Tool.Hook -> Ic.Hook; Tool.Pen -> Ic.Pen; Tool.HideEdge -> Ic.Eye
}

val EASINGS = listOf("linear" to "ثابتة", "ease" to "ناعمة", "ease_in" to "تتسارع", "ease_out" to "تتباطأ", "step" to "قفزة بدون حركة",
    "back" to "تتجاوز وترجع", "back_in_out" to "تستعد وتتجاوز", "bounce" to "ارتداد (نطّة)", "elastic" to "مطاط")

/** قائمة أنواع الحركة بين المفاتيح. */
@Composable
fun EasingMenu(st: WorkState, anchor: @Composable (() -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    var curve by remember { mutableStateOf(false) }
    Box {
        anchor { open = true }
        DropdownMenu(open, { open = false }) {
            EASINGS.forEach { (k, label) -> DropdownMenuItem({ Text(label) }, { open = false; st.setInterp(k, label) }) }
            HorizontalDivider()
            DropdownMenuItem({ Text("منحنى مخصص بالمقابض…") }, { open = false; curve = true })
        }
    }
    if (curve) CurveEditorDialog(st) { curve = false }
}

/** مجموعات المفاتيح: شنو يتسجّل لمن تحرك عظمة. */
@Composable
fun KeyingMenu(st: WorkState, anchor: @Composable (() -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val meta = st.project.summary.meta
    val cur = meta["keying"] ?: "all"; val whole = meta["keying_whole"] == "1"
    fun set(k: String, v: String) = st.run { st.project.call("set_meta", org.json.JSONObject().put("key", k).put("value", v)) }
    Box {
        anchor { open = true }
        DropdownMenu(open, { open = false }) {
            listOf("all" to "الدوران والموضع", "rot" to "الدوران بس", "loc" to "الموضع بس").forEach { (k, label) ->
                DropdownMenuItem({ Text((if (cur == k) "✓ " else "   ") + label) }, { open = false; set("keying", k); st.message = "يتسجّل: $label" })
            }
            HorizontalDivider()
            DropdownMenuItem({ Text((if (whole) "✓ " else "   ") + "سجّل كل الوضعية (كل العظام)") }, { open = false; set("keying_whole", if (whole) "0" else "1") })
        }
    }
}

/** محرر المنحنى: مقبضين تسحبهم بإصبعك، والمنحنى يتحدث مباشرة؛ يتطبق على مفاتيح هالإطار. */
@Composable
fun CurveEditorDialog(st: WorkState, onClose: () -> Unit) {
    var h by remember { mutableStateOf(floatArrayOf(0.42f, 0f, 0.58f, 1f)) }
    val presets = listOf("ناعم" to floatArrayOf(0.42f, 0f, 0.58f, 1f), "يبطّي بالأول" to floatArrayOf(0.7f, 0f, 1f, 0.6f),
        "يبطّي بالآخر" to floatArrayOf(0f, 0.4f, 0.3f, 1f), "يتجاوز ويرجع" to floatArrayOf(0.3f, 1.5f, 0.6f, 1f), "يسحب لورا" to floatArrayOf(0.5f, -0.5f, 0.7f, 1f))
    AlertDialog(onDismissRequest = onClose, title = { Text("منحنى الحركة") }, text = {
        Column {
            Text("اسحب النقطتين البنفسجية والبرتقالية. اليمين = الزمن، فوق = القيمة.", fontSize = 12.sp, color = Brand.Muted)
            Spacer(Modifier.height(6.dp))
            Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(10.dp)).background(Color(0xFFF6F0EA))) {
                var drag by remember { mutableStateOf(-1) }
                androidx.compose.foundation.Canvas(Modifier.fillMaxSize().padding(20.dp).pointerInput(Unit) {
                    detectDragGestures(onDragStart = { o ->
                        val w = size.width.toFloat(); val hh = size.height.toFloat()
                        val p1 = androidx.compose.ui.geometry.Offset(h[0] * w, (1 - h[1]) * hh * 0.6f + hh * 0.2f)
                        val p2 = androidx.compose.ui.geometry.Offset(h[2] * w, (1 - h[3]) * hh * 0.6f + hh * 0.2f)
                        drag = if ((o - p1).getDistance() < (o - p2).getDistance()) 0 else 1
                    }, onDragEnd = { drag = -1 }) { c, _ ->
                        val w = size.width.toFloat(); val hh = size.height.toFloat()
                        val x = (c.position.x / w).coerceIn(0f, 1f); val y = (1 - (c.position.y - hh * 0.2f) / (hh * 0.6f)).coerceIn(-0.6f, 1.6f)
                        h = h.copyOf().also { if (drag == 0) { it[0] = x; it[1] = y } else if (drag == 1) { it[2] = x; it[3] = y } }
                    }
                }) {
                    val w = size.width; val hh = size.height
                    fun pt(x: Float, y: Float) = androidx.compose.ui.geometry.Offset(x * w, (1 - y) * hh * 0.6f + hh * 0.2f)
                    drawLine(Color(0xFFD8CFC6), pt(0f, 0f), pt(1f, 0f)); drawLine(Color(0xFFD8CFC6), pt(0f, 1f), pt(1f, 1f))
                    val path = androidx.compose.ui.graphics.Path()
                    for (i in 0..60) {
                        val u = i / 60f; val v = 1 - u
                        val x = 3 * v * v * u * h[0] + 3 * v * u * u * h[2] + u * u * u
                        val y = 3 * v * v * u * h[1] + 3 * v * u * u * h[3] + u * u * u
                        val p = pt(x, y); if (i == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
                    }
                    drawLine(Brand.VividPurple.copy(alpha = 0.5f), pt(0f, 0f), pt(h[0], h[1]), 3f)
                    drawLine(Brand.SunnyOrange.copy(alpha = 0.6f), pt(1f, 1f), pt(h[2], h[3]), 3f)
                    drawPath(path, Brand.DeepPurple, style = androidx.compose.ui.graphics.drawscope.Stroke(5f))
                    drawCircle(Brand.VividPurple, 16f, pt(h[0], h[1])); drawCircle(Brand.SunnyOrange, 16f, pt(h[2], h[3]))
                }
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                presets.forEach { (n, v) -> AssistChip({ h = v.copyOf() }, { Text(n, fontSize = 11.sp) }) }
            }
        }
    }, confirmButton = {
        TextButton({ st.setInterpObj(JSONObject().put("kind", "bezier").put("x1", h[0].toDouble()).put("y1", h[1].toDouble()).put("x2", h[2].toDouble()).put("y2", h[3].toDouble()), "منحنى مخصص"); onClose() }) { Text("طبّق على هالإطار") }
    }, dismissButton = { TextButton(onClose) { Text("إلغاء") } })
}

/** تسجيل صوت (حوار) من المايك مباشرة، ويبدي من الإطار الي كان عليه وقت ما بدأ التسجيل. */
@Composable
fun VoiceRecordChip(st: WorkState) {
    val (on, toggle) = rememberVoiceRecorder(st)
    AssistChip(toggle, { Text(if (on) "⏹ إيقاف التسجيل" else "🎙 سجّل صوت") })
}

/** يرجّع (دا يسجّل؟، زر البدء/الإيقاف). */
@Composable
fun rememberVoiceRecorder(st: WorkState): Pair<Boolean, () -> Unit> {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    var rec by remember { mutableStateOf<android.media.MediaRecorder?>(null) }
    var file by remember { mutableStateOf<java.io.File?>(null) }
    var startFrame by remember { mutableStateOf(0) }
    fun start() {
        val f = java.io.File(ctx.cacheDir, "rec_${System.currentTimeMillis()}.m4a")
        val r = (if (android.os.Build.VERSION.SDK_INT >= 31) android.media.MediaRecorder(ctx) else @Suppress("DEPRECATION") android.media.MediaRecorder()).apply {
            setAudioSource(android.media.MediaRecorder.AudioSource.MIC)
            setOutputFormat(android.media.MediaRecorder.OutputFormat.MPEG_4)
            setAudioEncoder(android.media.MediaRecorder.AudioEncoder.AAC)
            setAudioSamplingRate(44100); setAudioEncodingBitRate(128_000)
            setOutputFile(f.absolutePath); prepare(); start()
        }
        rec = r; file = f; startFrame = st.frame
        st.message = "دا يسجّل… اضغط «إيقاف التسجيل» من تخلص"
    }
    fun stop() {
        val r = rec ?: return; rec = null
        val ok = runCatching { r.stop() }.isSuccess; r.release()
        val f = file ?: return
        if (!ok || f.length() < 1000) { st.message = "التسجيل قصير كلش"; return }
        st.run { com.risha.studio.export.AudioMix.add(st.project, "تسجيل ${java.text.SimpleDateFormat("HH:mm:ss", java.util.Locale.US).format(java.util.Date())}", "audio/mp4", f.readBytes(), startFrame.toFloat()) }
        st.audioRev++; st.message = "انضاف التسجيل من الإطار ${startFrame + 1}"; f.delete()
    }
    val perm = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) runCatching { start() }.onFailure { st.message = "ما اشتغل المايك: ${it.message}" } else st.message = "لازم توافق على المايك حتى تسجل"
    }
    DisposableEffect(Unit) { onDispose { rec?.let { runCatching { it.stop() }; it.release() } } }
    return (rec != null) to {
        if (rec != null) stop()
        else if (androidx.core.content.ContextCompat.checkSelfPermission(ctx, android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED) runCatching { start() }.onFailure { st.message = "ما اشتغل المايك: ${it.message}" }
        else perm.launch(android.Manifest.permission.RECORD_AUDIO)
    }
}

/** أزرار العظام الأربعة: نفسها بالأشرطة العريضة وبالشريط الطولي. */
@Composable
fun BoneButtons(st: WorkState, button: @Composable (Ic, String, Boolean, () -> Unit) -> Unit) {
    button(Ic.Bone, "إظهار العظام", st.showBones) { st.showBones = !st.showBones }
    button(Ic.Joystick, if (st.boneCircles) "تحكم: دوائر" else "تحكم: عظام", st.boneCircles) { st.boneCircles = !st.boneCircles; st.showBones = true; st.redraw() }
    button(Ic.Rig, "كل العظام", st.showBones && st.allBones) { st.allBones = !(st.showBones && st.allBones); st.showBones = true; st.touch() }
    button(Ic.Palette, "ألوان العظام", st.showBones && st.limbColors) { st.limbColors = !(st.showBones && st.limbColors); st.showBones = true; st.touch() }
    button(Ic.Tree, "حالة العظام", st.boneStatus) { st.boneStatus = !st.boneStatus; if (st.boneStatus) st.showBones = true; st.touch() }
}
