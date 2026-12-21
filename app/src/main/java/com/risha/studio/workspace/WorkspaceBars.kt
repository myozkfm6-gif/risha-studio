package com.risha.studio.workspace

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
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

/** ألوان مساحة العمل الداكنة بالعرضي (هوية ريشة على خلفية داكنة). */
object Ws {
    val Bg = Color(0xFF1C1722)
    val Bar = Color(0xFF26202E)
    val Bar2 = Color(0xFF2E2738)
    val Stage = Color(0xFF15111A)
    val Btn = Color(0xFF3A3245)
    val Text = Color(0xFFF3ECF5)
    val Dim = Color(0xFFA696AE)
}

@Composable
private fun WBtn(icon: Ic?, label: String, selected: Boolean = false, enabled: Boolean = true, text: Boolean = false, accent: Color = Brand.SunnyOrange, onClick: () -> Unit) {
    Row(Modifier.padding(horizontal = 2.dp).height(32.dp).clip(RoundedCornerShape(9.dp))
        .background(if (selected) accent else Ws.Btn).clickable(enabled = enabled, onClick = onClick).padding(horizontal = if (text) 10.dp else 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        val tint = if (!enabled) Ws.Dim.copy(alpha = 0.4f) else if (selected) Color.White else Ws.Text
        if (icon != null) Icon(icon, tint, 18.dp)
        if (text) { if (icon != null) Spacer(Modifier.width(5.dp)); Text(label, color = tint, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1) }
    }
}

@Composable
private fun Sep() = Box(Modifier.padding(horizontal = 4.dp).width(1.dp).height(22.dp).background(Ws.Dim.copy(alpha = 0.3f)))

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
    // ── الشريط 1 ──
    Row(Modifier.fillMaxWidth().height(42.dp).background(Ws.Bar).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        WBtn(Ic.Back, "رجوع", onClick = onBack)
        Image(androidx.compose.ui.res.painterResource(com.risha.studio.R.drawable.brand_icon), null, Modifier.padding(horizontal = 6.dp).size(26.dp).clip(RoundedCornerShape(7.dp)))
        Column(Modifier.widthIn(max = 220.dp)) {
            Text(s.name, color = Ws.Text, fontWeight = FontWeight.ExtraBold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("مشروع رقم $number · " + if (saving) "جارٍ الحفظ…" else if (s.dirty) "غير محفوظ" else "محفوظ ✓", color = Ws.Dim, fontSize = 10.sp, maxLines = 1)
        }
        Spacer(Modifier.weight(1f))
        WBtn(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل", selected = true, text = true, accent = Color(0xFF2FA35A)) { st.playing = !st.playing }
        Sep()
        WBtn(Ic.Undo, "تراجع", enabled = s.canUndo) { st.run { st.project.undo() }; st.refreshBox() }
        WBtn(Ic.Redo, "إعادة", enabled = s.canRedo) { st.run { st.project.redo() }; st.refreshBox() }
        WBtn(Ic.Save, "حفظ", onClick = onSave)
        WBtn(Ic.Download, "تصدير", text = true, onClick = onExport)
        Box {
            WBtn(Ic.More, "القائمة", text = true) { menu = true }
            DropdownMenu(menu, { menu = false }) {
                listOf("settings" to "الإعدادات", "about" to "من نحن", "policy" to "سياسة الاستخدام", "privacy" to "الخصوصية", "licenses" to "التراخيص والمصادر", "shortcuts" to "دليل الاستخدام")
                    .forEach { (k, v) -> DropdownMenuItem({ Text(v) }, { menu = false; onInfo(k) }) }
            }
        }
    }
    // ── الشريط 2: الأوضاع والأدوات ──
    Row(Modifier.fillMaxWidth().height(42.dp).background(Ws.Bar2).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Mode.entries.forEach { m ->
            WBtn(when (m) { Mode.Draw -> Ic.Brush; Mode.Rig -> Ic.Bone; Mode.Animate -> Ic.Film }, m.label, st.mode == m, text = true, accent = Color(0xFF4F7CFF)) { st.mode = m }
        }
        Sep()
        when (st.mode) {
            Mode.Draw -> {
                Tool.entries.forEach { t ->
                    WBtn(when (t) { Tool.Brush -> Ic.Brush; Tool.Eraser -> Ic.Eraser; Tool.Fill -> Ic.Fill; Tool.Line -> Ic.Line; Tool.Rect -> Ic.Rect
                        Tool.Ellipse -> Ic.Ellipse; Tool.Select -> Ic.Lasso; Tool.Picker -> Ic.Eyedropper }, t.label, st.tool == t) { st.tool = t }
                }
            }
            Mode.Rig -> {
                WBtn(Ic.Plus, "إضافة عظمة", st.rigTool == RigTool.Add, text = true) { st.rigTool = RigTool.Add }
                WBtn(Ic.Move, "تحريك العظمة", st.rigTool == RigTool.Pose, text = true) { st.rigTool = RigTool.Pose }
                WBtn(Ic.Wand, "بناء تلقائي", text = true, onClick = onBuild)
                WBtn(Ic.Link, "ربط تلقائي", text = true) { st.autoBind() }
                WBtn(null, "أوزان تلقائية", text = true) { st.autoWeight() }
                WBtn(Ic.Joystick, "ترتيب العصي", st.ctlEdit, text = true) { st.ctlEdit = !st.ctlEdit }
            }
            Mode.Animate -> {
                PoseMode.entries.forEach { m ->
                    WBtn(when (m) { PoseMode.Rotate -> Ic.Rig; PoseMode.Ik -> Ic.Ik; PoseMode.Move -> Ic.Move }, m.label, st.poseMode == m, text = true) { st.poseMode = m }
                }
                WBtn(Ic.Key, "حذف مفاتيح الإطار", text = true) { st.clearKeys() }
            }
        }
        Sep()
        WBtn(Ic.Layers, "الطبقات", panel == "layers", text = true) { toggle("layers") }
        WBtn(Ic.Tree, "الهيكل", panel == "skeleton", text = true) { toggle("skeleton") }
        WBtn(Ic.Character, "الشخصية", panel == "character", text = true) { toggle("character") }
        WBtn(Ic.Turn, "الاتجاهات", panel == "views", text = true) { toggle("views") }
        WBtn(Ic.Palette, "الألوان", panel == "color", text = true) { toggle("color") }
    }
    // ── الشريط 3: العرض ──
    Row(Modifier.fillMaxWidth().height(40.dp).background(Ws.Bar).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        WBtn(Ic.Spark, "حركات جاهزة", text = true, selected = true, onClick = onPresets)
        Box {
            WBtn(Ic.Plus, "إضافة", text = true) { addMenu = true }
            DropdownMenu(addMenu, { addMenu = false }) {
                DropdownMenuItem({ Text("طبقة رسم") }, { addMenu = false; st.addLayer() })
                DropdownMenuItem({ Text("خلية رسم بهذا الإطار") }, { addMenu = false; st.newCell(false) })
                DropdownMenuItem({ Text("عصا تحكم للعظمة المختارة") }, { addMenu = false; st.selBone?.let { st.addControllerFor(it) } ?: run { st.message = "اختر عظمة أولاً" } })
                DropdownMenuItem({ Text("توليد كل العصي") }, { addMenu = false; st.rigOp("generate_controllers", JSONObject()) { "انضافت ${(it as JSONObject).getInt("added")} عصا" } })
            }
        }
        Sep()
        WBtn(null, "الشبكة", st.showGrid, text = true) { st.showGrid = !st.showGrid }
        WBtn(Ic.Bone, "العظام", st.showBones, text = true) { st.showBones = !st.showBones }
        WBtn(null, "المسارات", st.showPaths, text = true) { st.showPaths = !st.showPaths }
        WBtn(Ic.Onion, "بصل", st.onion, text = true) { st.onion = !st.onion }
        WBtn(Ic.Joystick, "العصي", st.showControllers, text = true) { st.showControllers = !st.showControllers }
        WBtn(null, "لوحة الخصائص", st.sidePanel, text = true) { st.sidePanel = !st.sidePanel }
        Sep()
        WBtn(Ic.Zoom, "${(st.view.scale * 100).roundToInt()}٪ ملاءمة", text = true) { st.viewInit = false; st.touch() }
        Box(Modifier.padding(horizontal = 4.dp).size(26.dp).clip(RoundedCornerShape(50)).background(Color(st.color)).border(2.dp, Color.White, RoundedCornerShape(50))
            .clickable { toggle("color") })
    }
}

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
    AlertDialog(onDismissRequest = onDismiss, title = { Text("حركات جاهزة بالعظام") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            list.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { row.forEach { (k, v) -> FilterChip(sel == k, { sel = k }, { Text(v, fontSize = 12.sp) }) } }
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
                val frames = secs * s.fps
                st.project.begin()
                try {
                    if (frames != s.frames) st.project.exec(cmd("set_doc", "frames" to frames))
                    val r = st.project.call("apply_preset", obj("name" to sel, "from" to 0, "to" to frames - 1, "across" to across, "direction" to dir, "strength" to strength.toDouble())) as JSONObject
                    st.project.commit()
                    val w = r.getJSONArray("warnings")
                    st.message = "تمت الحركة: ${r.getInt("keys")} مفتاح على ${r.getInt("bones")} عظمة خلال $secs ثانية." + (0 until w.length()).joinToString("") { "\n⚠ " + w.getString(it) }
                    st.mode = Mode.Animate; st.frame = 0
                } catch (e: EngineError) { st.project.rollback(); throw e }
            }
            onDismiss()
        }) { Text("تطبيق") }
    }, dismissButton = { TextButton(onDismiss) { Text("إلغاء") } })
}
