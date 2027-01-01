package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.WritingDialog
import com.risha.studio.ui.tapHidesKeyboard
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** أمر بالبحث: اسم + كلمات بحث إضافية + التنفيذ. */
class Cmd(val name: String, val keys: String, val run: () -> Unit)

/** يطابق الحروف العربية بدون همزات وتاء مربوطة حتى «اضافه» تلكى «إضافة». */
fun normAr(s: String) = s.lowercase()
    .replace(Regex("[إأآٱ]"), "ا").replace('ة', 'ه').replace('ى', 'ي').replace(Regex("[\u064B-\u0652\u0640]"), "")

fun commandList(st: WorkState, onExport: () -> Unit, onSave: () -> Unit): List<Cmd> {
    val out = ArrayList<Cmd>()
    Tool.entries.forEach { t -> out += Cmd("أداة: ${t.label}", "رسم ${t.name}") { st.mode = Mode.Draw; st.tool = t } }
    Mode.entries.forEach { m -> out += Cmd("وضع: ${m.label}", m.name) { st.mode = m } }
    out += Cmd("تشغيل / إيقاف", "play شغل وقف") { st.playing = !st.playing }
    out += Cmd("تراجع", "undo رجوع") { st.run { st.project.undo() }; st.refreshBox() }
    out += Cmd("إعادة", "redo") { st.run { st.project.redo() }; st.refreshBox() }
    out += Cmd("حفظ", "save") { onSave() }
    out += Cmd("تصدير فيديو أو صورة", "export mp4 gif png فيديو") { onExport() }
    out += Cmd("ميزات إضافية", "تدرج ظل فرشة رسمة قصة ضوء ضباب ملاحظة اختصارات مزج سقوط قوس more") { st.moreOpen = true }
    out += Cmd("قلب العرض (مرآة)", "flip مراية عكس") { st.toggleFlipView() }
    out += Cmd("قلب الطول (فوق ↔ جوه)", "flip vertical قلب افقي راس جوه") { st.toggleFlipViewV() }
    out += Cmd("قلب رسم الطبقة عمودي", "flip layer vertical قلب الطبقة فوق جوه") { st.flipLayer(true) }
    out += Cmd("قلب رسم الطبقة أفقي", "flip layer horizontal قلب الطبقة يمين يسار مراية") { st.flipLayer(false) }
    out += Cmd("العرض الرمادي", "gray رمادي ابيض اسود قيم") { st.grayView = !st.grayView }
    out += Cmd("الشبكة", "grid") { st.showGrid = !st.showGrid }
    out += Cmd("قشر البصل", "onion شفاف الاطار السابق") { st.onion = !st.onion }
    Lab.entries.forEach { l -> out += Cmd("ميزات ريشة: ${l.label}", l.name + " " + l.hint) { st.askPanel = "plus"; st.lab = l } }
    out += Cmd("ميزات ريشة (الكل)", "منحني تنقيط ظل نمط مجسم obj سائل كرة فيزياء اجسام يرسم نفسه") { st.askPanel = "plus" }
    out += Cmd("شاشة نظيفة للبث", "stream بث تيك توك يوتيوب شاشه خضراء") { st.clean = true }
    out += Cmd("طبقة جديدة", "layer اضافه طبقه") { st.addLayer() }
    out += Cmd("تكرار الطبقة", "duplicate نسخ") { st.duplicateLayer(st.layerId) }
    out += Cmd("ادمج الطبقة ويا الي تحت", "merge دمج") { st.mergeDown(st.layerId) }
    out += Cmd("ارسم فوق الطبقة بس (قص)", "clip قص تلوين") { st.drawAboveOnly(st.layerId) }
    out += Cmd("فرّغ رسمة هالإطار", "clear مسح تفريغ") { st.clearLayer(st.layerId, false) }
    out += Cmd("الرسمات على الاثنين", "retime twos توقيت") { st.retime(2) }
    out += Cmd("الرسمات على الواحد", "retime ones توقيت") { st.retime(1) }
    out += Cmd("ذهاب وإياب", "ping pong عكس") { st.pingPong() }
    out += Cmd("خطوط سرعة", "speed lines تركيز") { st.speedLines("parallel") }
    out += Cmd("خطوط تركيز", "focus radial مانغا") { st.speedLines("radial") }
    out += Cmd("رسومات وسيطة (كل إطارين)", "inbetween وسيط") { st.inbetween(2) }
    out += Cmd("مساعد المسافات (مخطط التوقيت)", "spacing chart تسهيل وسيط") { st.spacingOpen = true }
    out += Cmd("سوّي نسخة رمز", "symbol رمز") { st.symbolInstance(st.layerId) }
    out += Cmd("الخط الذكي (يعدّل الأشكال)", "smart شكل دائره مربع") { st.smartStroke = !st.smartStroke }
    if (st.project.summary.bones.isNotEmpty()) out += Cmd("نقل حي: مسرح بنسخ من الشخصية وكاميرا 360", "live stage crowd clone camera 360 مسرح نسخ نقل حي كاميرا تصوير جمهور") { st.liveStage = true }
    out += Cmd("حرّك الشخصية بوجهك (كاميرا)", "camera face capture كامره كاميرا وجه اداء تصوير") { st.perform = "cam" }
    out += Cmd("انقل حركة إنسان من فيديو للشخصية", "video motion capture mocap فيديو حركة رقص نقل") { st.perform = "video" }
    out += Cmd("حرّك فم الشخصية بصوتك مباشر (مايك)", "mic voice live lipsync مايك صوت شفاه") { st.perform = "mic" }
    out += Cmd("خلّي الشخصية تحچي (كلام مكتوب)", "speak talk lipsync فم شفاه حجي كلام مزامنه") { st.speakOpen = true }
    out += Cmd("مخزن شخصياتي: احفظ أو ضيف شخصية", "character library store مخزن شخصيه اضافه") { st.castOpen = true }
    out += Cmd("رسمتك تتحرك: صوّر رسمة من الورقة وتصير شخصية بعظام", "photo drawing paper scan رسمه ورقه صوره كاميرا طفل شخصيه") { st.drawingOpen = true }
    out += Cmd("لفّة الشخصية 360: من رسمة أمام ورسمة جنب", "turn around 360 rotate لفه دوران التفاف جنب امام") { st.turnOpen = true }
    out += Cmd("مصلّح المفاصل: كوع وركبة بدون تشوه", "joint fix elbow knee مفصل كوع ركبه تشوه اصلاح") { st.jointsOpen = true }
    out += Cmd("المخرج: رقص على الأغنية ومشي الحيوانات", "dance walk gait رقص ركص دبكة مشي ركض قفز حيوان ايقاع") { st.stage = Stage.Move }
    out += Cmd("المخرج: انقل حركة شخصية لشخصية", "copy motion retarget نسخ لصق حركه") { st.stage = Stage.Move }
    out += Cmd("المخرج: لقطات كاميرا بعمق ثلاثي", "camera depth parallax 3d كاميرا لقطه تقريب عمق سحب") { st.stage = Stage.Camera }
    out += Cmd("المخرج: مصافحة وحضن ودفعة", "handshake hug push highfive شخصيتين كفك") { st.stage = Stage.Two }
    out += Cmd("المخرج: حوار بين شخصيتين", "dialogue talk حوار سوالف كلام") { st.stage = Stage.Talk }
    out += Cmd("المخرج: ترجمة كلمة كلمة", "subtitles captions ترجمه كتابه نص") { st.stage = Stage.Talk }
    out += Cmd("المخرج: خلّي الإيد تمسك شي", "hold grab object مسك يمسك رمي كره كوب") { st.stage = Stage.Hold }
    out += Cmd("المخرج: جمهور", "crowd ناس زحام جمهور") { st.stage = Stage.Hold }
    out += Cmd("ألوان وملابس الشخصية", "clothes outfit color ملابس لون قميص طقم") { st.stage = Stage.Wear }
    out += Cmd("مخزن الأصوات وصوت الخطوات", "sound sfx footsteps صوت خطوات مؤثرات مطر جرس") { st.stage = Stage.Sound }
    out += Cmd("هوا على المشهد كله", "wind ريح هوا نسيم يتمايل") { st.stage = Stage.Wind }
    out += Cmd("تعابير الوجه (فرحان، حزين، معصّب…)", "face expression mood تعبير حزين فرحان خايف متفاجئ نعسان زعلان وجه حواجب") { st.faceOpen = true }
    out += Cmd("رمش وتنفس تلقائي", "blink breathe عين ترمش نفس") { st.autoAlive(null) }
    if (st.hasTwins()) out += Cmd("وزّع الحركة على كل الزوايا", "twins زوايا هياكل نسخ حركه") { st.copyToTwins() }
    out += Cmd("الماكرو: سجّل خطوات وأعدها", "macro تسجيل اعاده") { st.macroOpen = true }
    out += Cmd("مرجع ثلاثي الأبعاد", "3d مانيكان راس مكعب كره مجسم") { st.ref3dOpen = true }
    out += Cmd("أداة القلم بالمنحنيات", "pen bezier منحني نقاط") { st.mode = Mode.Draw; st.tool = Tool.Pen }
    out += Cmd("المسطرة المنحنية", "french curve مسطره منحنيه") { st.ruler = 4 }
    out += Cmd("إظهار/إخفاء القائمة الدائرية", "pie دائريه قائمه") { st.pieOn = !st.pieOn }
    return out
}

@Composable
fun CommandSearchDialog(st: WorkState, onExport: () -> Unit, onSave: () -> Unit, onDismiss: () -> Unit) {
    var q by remember { mutableStateOf("") }
    val all = remember { commandList(st, onExport, onSave) }
    val nq = normAr(q.trim())
    val shown = if (nq.isEmpty()) all else all.filter { c -> nq.split(' ').filter { it.isNotBlank() }.all { w -> normAr(c.name + " " + c.keys + " " + com.risha.studio.ui.tr(c.name)).contains(w) } }
    val fr = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { fr.requestFocus() } }
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = onDismiss, title = { Text("ابحث عن أمر") },
        text = { Column {
            OutlinedTextField(q, { q = it }, Modifier.fillMaxWidth().focusRequester(fr), singleLine = true, placeholder = { Text("مثلاً: دمج، رمادي، توقيت") })
            Spacer(Modifier.height(6.dp))
            if (shown.isEmpty()) Text("ماكو أمر بهالاسم", fontSize = 13.sp)
            LazyColumn(Modifier.heightIn(max = 360.dp)) {
                items(shown) { c -> Text(c.name, Modifier.fillMaxWidth().clickable { onDismiss(); c.run() }.padding(vertical = 10.dp, horizontal = 4.dp), fontSize = 15.sp) }
            }
        } },
        confirmButton = { TextButton(onDismiss) { Text("سكّر") } })
}
