package com.risha.studio.home

import com.risha.studio.ui.AlertDialog
import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.R
import com.risha.studio.engine.Project
import com.risha.studio.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private data class Preset(val title: String, val w: Int, val h: Int, val fps: Int, val frames: Int)
private val presets = listOf(
    Preset("أفقي 16:9", 1920, 1080, 24, 48),
    Preset("عمودي 9:16", 1080, 1920, 24, 48),
    Preset("مربع 1:1", 1080, 1080, 24, 48),
    Preset("لوحة رسم A4", 2480, 3508, 12, 1),
)

@Composable
fun HomeScreen(store: ProjectStore, onOpen: (Project) -> Unit, onShowIntro: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var entries by remember { mutableStateOf(store.list()) }
    var query by remember { mutableStateOf("") }
    var newDialog by remember { mutableStateOf<Preset?>(null) }
    var showNew by remember { mutableStateOf(false) }
    var menuFor by remember { mutableStateOf<ProjectEntry?>(null) }
    var versionsFor by remember { mutableStateOf<ProjectEntry?>(null) }
    var renameFor by remember { mutableStateOf<ProjectEntry?>(null) }
    var deleteFor by remember { mutableStateOf<ProjectEntry?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var batchOpen by remember { mutableStateOf(false) }
    var batchStatus by remember { mutableStateOf<String?>(null) }
    var about by remember { mutableStateOf(false) }
    var info by remember { mutableStateOf<String?>(null) }
    var exAll by remember { mutableStateOf<String?>(null) }
    var agentsRoom by remember { mutableStateOf(false) }
    val examples = remember { Examples.items }
    fun reload() { entries = store.list() }
    fun openExample(e: Example) {
        scope.launch {
            busy = true
            val r = withContext(Dispatchers.IO) { runCatching { store.import(Examples.bytes(ctx, e), e.title) } }
            busy = false
            r.onSuccess { (p, _) -> exAll = null; reload(); onOpen(p) }.onFailure { message = "تعذّر فتح المثال: ${it.message}" }
        }
    }

    fun openFile(f: java.io.File) = scope.launch {
        busy = true
        val r = withContext(Dispatchers.IO) { runCatching { Project.open(f) } }
        busy = false
        r.onSuccess { (p, warn) -> if (warn.isNotBlank()) message = warn; onOpen(p) }
            .onFailure { message = "تعذّر فتح المشروع: ${it.message}" }
    }

    /** ملف أو أكثر (أجزاء أرشيف مقسوم، كم صورة، كم مشروع). ننسخها للقرص بدون ما نحملها بالذاكرة، فالكبيرة تفتح على الأجهزة الضعيفة. */
    fun importUris(uris: List<Uri>) = scope.launch {
            if (uris.isEmpty()) return@launch
            busy = true
            val r = withContext(Dispatchers.IO) { runCatching { ImportFiles.open(ctx, store, uris) } }
            busy = false
            r.onSuccess { (p, warn) -> if (warn.isNotBlank()) message = warn; reload(); onOpen(p) }
                .onFailure { message = it.message ?: "تعذّر استيراد الملف" }
    }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { importUris(it) }
    // ملفات وصلت من مشاركة أو «فتح بواسطة»: نستوردها ونفتح الأول، والباقي ينحفظ بالقائمة
    LaunchedEffect(com.risha.studio.Incoming.uris) {
        val list = com.risha.studio.Incoming.uris
        if (list.isEmpty()) return@LaunchedEffect
        com.risha.studio.Incoming.uris = emptyList()
        importUris(list)
    }

    var draft by remember { mutableStateOf(Drafts.left(store.dir).firstOrNull()) }
    draft?.let { (f, d) ->
        com.risha.studio.ui.AlertDialog(onDismissRequest = {}, title = { Text("نرجّع شغلك؟") },
            text = { Text("ريشة انطفت قبل ما ينحفظ «${f.nameWithoutExtension}». عندنا نسخة من آخر شغلك بيه.") },
            confirmButton = { TextButton({ draft = null; scope.launch {
                busy = true
                val r = withContext(Dispatchers.IO) { runCatching { Drafts.restore(f, d) } }
                busy = false
                r.onSuccess { reload(); onOpen(it) }.onFailure { message = "تعذّر فتح المشروع: ${it.message}" }
            } }) { Text("رجّعه") } },
            dismissButton = { TextButton({ d.delete(); draft = Drafts.left(store.dir).firstOrNull() }) { Text("امسح النسخة") } })
    }
    // ريشة طاحت آخر مرة: نعرض مشاركة التقرير (ما ينرسل أي شي من نفسه)
    val crashCtx = androidx.compose.ui.platform.LocalContext.current
    var crash by remember { mutableStateOf<java.io.File?>(null) }
    LaunchedEffect(Unit) { kotlinx.coroutines.delay(1200); crash = withContext(Dispatchers.IO) { com.risha.studio.engine.CrashLog.file(crashCtx).takeIf { it.length() > 0 } } }
    if (draft == null) crash?.let { f ->
        com.risha.studio.ui.AlertDialog(onDismissRequest = { f.delete(); crash = null }, title = { Text("ريشة وگفت آخر مرة") },
            text = { Text("عندنا تقرير صغير يبيّن السبب (نوع الجهاز ومكان الخطأ بس، بدون رسوماتك). شاركه ويانا حتى نصلحها.") },
            confirmButton = { TextButton({ crash = null; runCatching { shareFile(crashCtx, f, "text/plain") }; f.delete() }) { Text("شارك التقرير") } },
            dismissButton = { TextButton({ f.delete(); crash = null }) { Text("لا، شكراً") } })
    }
    Box(Modifier.fillMaxSize().background(Brand.bgGradient)) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).systemBarsPadding().padding(horizontal = 18.dp)) {
            // الرأس
            Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.brand_icon), null, Modifier.size(44.dp).clip(RoundedCornerShape(12.dp)).clickable { about = true })
                Spacer(Modifier.width(10.dp))
                BrandWordmark(24)
                Spacer(Modifier.width(8.dp))
                com.risha.studio.ui.BlinkingR(30.dp)
                Spacer(Modifier.weight(1f))
                Box(Modifier.size(42.dp).clip(CircleShape).background(Brand.Surface).clickable { batchOpen = true }, contentAlignment = Alignment.Center) { Icon(Ic.Export, Brand.DeepPurple, 22.dp) }
                Spacer(Modifier.width(8.dp))
                Box(Modifier.size(42.dp).clip(CircleShape).background(Brand.Surface).clickable { info = "settings" }, contentAlignment = Alignment.Center) { Icon(Ic.Settings, Brand.DeepPurple, 22.dp) }
                Spacer(Modifier.width(8.dp))
                Box(Modifier.size(46.dp).shadow(6.dp, CircleShape).clip(CircleShape).background(Brand.buttonGradient).clickable { showNew = true },
                    contentAlignment = Alignment.Center) { Icon(Ic.Plus, Color.White, 24.dp) }
            }
            Spacer(Modifier.height(14.dp))
            Text("ابدأ شيئاً مذهلاً", style = MaterialTheme.typography.headlineMedium, color = Brand.DeepPurple)
            Text("ارسم، اربط العظام، وحرّك شخصياتك", color = Brand.Muted, fontSize = 14.sp)
            Spacer(Modifier.height(12.dp))
            // البحث
            Row(Modifier.fillMaxWidth().height(48.dp).clip(RoundedCornerShape(16.dp)).background(Brand.Surface).border(1.dp, Brand.Line, RoundedCornerShape(16.dp))
                .padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.Search, Brand.Muted, 20.dp)
                Spacer(Modifier.width(8.dp))
                Box(Modifier.weight(1f)) {
                    if (query.isEmpty()) Text("ابحث في مشاريعك والأمثلة", color = Brand.Muted, fontSize = 14.sp)
                    BasicTextField(query, { query = it }, singleLine = true, textStyle = TextStyle(fontFamily = Cairo, fontSize = 15.sp, color = Brand.Charcoal), modifier = Modifier.fillMaxWidth())
                }
                if (query.isNotEmpty()) Box(Modifier.clickable { query = "" }) { Icon(Ic.Close, Brand.Muted, 18.dp) }
            }
            Spacer(Modifier.height(16.dp))
            var learn by remember { mutableStateOf(!com.risha.studio.workspace.Lesson.done(ctx)) }
            if (learn) {
                Row(Modifier.fillMaxWidth().shadow(4.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(Brand.buttonGradient).clickable {
                    val e = Examples.items.firstOrNull { it.file == com.risha.studio.workspace.Lesson.EXAMPLE }
                    if (e != null) scope.launch {
                        busy = true
                        val r = withContext(Dispatchers.IO) { runCatching { store.import(Examples.bytes(ctx, e), "درس ريشة").first.also { com.risha.studio.workspace.Lesson.prepare(it) } } }
                        busy = false
                        r.onSuccess { com.risha.studio.workspace.Lesson.want(); reload(); onOpen(it) }.onFailure { message = "تعذّر فتح المثال: ${it.message}" }
                    }
                }.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Ic.Spark, Color.White, 26.dp); Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) {
                        Text("تعلّم ريشة بدقيقتين", color = Color.White, fontWeight = FontWeight.ExtraBold, fontSize = 16.sp)
                        Text("ترسم وتحرّك شخصية بإيدك، خطوة خطوة", color = Color.White, fontSize = 12.sp)
                    }
                    Box(Modifier.clip(CircleShape).clickable { com.risha.studio.workspace.Lesson.finish(ctx); learn = false }.padding(8.dp)) { Icon(Ic.Close, Color.White, 18.dp) }
                }
                Spacer(Modifier.height(16.dp))
            }
            // أدوات سريعة: كل زر ينشئ مشروعاً حقيقياً أو يفتح الاستيراد
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                IconTile(Ic.Brush, Brand.SunnyOrange, label = "رسم جديد") { newDialog = presets[0] }
                IconTile(Ic.Bone, Brand.VividPurple, label = "شخصية بالعظام") { newDialog = presets[1].copy(title = "شخصية") }
                IconTile(Ic.Frames, Brand.RoosterRed, label = "إطار بإطار") { newDialog = presets[2].copy(title = "تحريك", fps = 12, frames = 24) }
                IconTile(Ic.Folder, Brand.SkyBlue, label = "استيراد") { importer.launch(arrayOf("*/*")) }
            }
            Spacer(Modifier.height(14.dp))
            AssistantCard(store, onOpen = { p -> reload(); onOpen(p) }, onMessage = { reload() })
            Spacer(Modifier.height(10.dp))
            // غرفة الوكلاء: فريق على السيرفر (المخرج، خبير العظام، المحرّك، الناقد)
            Row(Modifier.fillMaxWidth().shadow(6.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp))
                .background(Brush.horizontalGradient(listOf(Brand.DeepPurple, Brand.VividPurple))).clickable { agentsRoom = true }.padding(14.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.Character, Color.White, 26.dp); Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text("غرفة الوكلاء", color = Color.White, fontWeight = FontWeight.ExtraBold, fontSize = 16.sp)
                    Text("فريق يحرّك مشروعك: مخرج، خبير عظام، محرّك، ناقد", color = Color.White.copy(alpha = 0.85f), fontSize = 11.sp)
                }
                Icon(Ic.Arrow, Color.White, 20.dp)
            }
            Spacer(Modifier.height(10.dp))
            var montage by remember { mutableStateOf(false) }
            Row(Modifier.fillMaxWidth().shadow(4.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(Brand.Surface).clickable { montage = true }.padding(14.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.Film, Brand.DeepPurple, 26.dp); Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text("محرّر الفيديو", color = Brand.DeepPurple, fontWeight = FontWeight.ExtraBold, fontSize = 16.sp)
                    Text("اجمع مشاهدك بفيلم واحد: انتقالات ونصوص وموسيقى، لحد 4K", color = Brand.Muted, fontSize = 11.sp)
                }
                Icon(Ic.Arrow, Brand.DeepPurple, 20.dp)
            }
            if (montage) MontageScreen(store) { montage = false }
            Spacer(Modifier.height(10.dp))
            var liveDraw by remember { mutableStateOf(false) }
            Row(Modifier.fillMaxWidth().shadow(6.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(Brand.buttonGradient).clickable { liveDraw = true }.padding(14.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.LiveDraw, Color.White, 28.dp); Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text("رسم حي LIVE DRAW", color = Color.White, fontWeight = FontWeight.ExtraBold, fontSize = 16.sp)
                    Text("صورة شخصية تنرسم من جديد بطبقات منفصلة وعظام", color = Color.White, fontSize = 11.sp)
                }
                Icon(Ic.Arrow, Color.White, 20.dp)
            }
            if (liveDraw) com.risha.studio.livedraw.LiveDrawScreen(store, onOpen = { p -> liveDraw = false; reload(); onOpen(p) }, onClose = { liveDraw = false })
            if (agentsRoom) com.risha.studio.agents.AgentsRoom(store, onOpen = { p -> agentsRoom = false; reload(); onOpen(p) }, onClose = { agentsRoom = false; reload() })
            Spacer(Modifier.height(14.dp))
            // بطاقة رئيسية
            Box(Modifier.fillMaxWidth().height(178.dp).shadow(10.dp, RoundedCornerShape(24.dp)).clip(RoundedCornerShape(24.dp))
                .background(Brush.linearGradient(listOf(Brand.DeepPurple, Brand.VividPurple, Brand.RoosterRed))).clickable { newDialog = presets[0] }) {
                Image(painterResource(R.drawable.onboard_3), null, Modifier.fillMaxHeight().width(160.dp).align(Alignment.CenterStart), contentScale = ContentScale.Crop, alpha = 0.95f)
                Column(Modifier.align(Alignment.CenterEnd).padding(18.dp).fillMaxWidth(0.58f)) {
                    Text("ربط العظام الذكي", color = Color.White, fontWeight = FontWeight.ExtraBold, fontSize = 20.sp)
                    Text("ارسم شخصيتك، واضغط «ربط تلقائي» لتحصل على هيكل جاهز للتحريك.", color = Color(0xE6FFFFFF), fontSize = 12.sp, lineHeight = 17.sp)
                    Spacer(Modifier.height(8.dp))
                    Pill("ابدأ الآن", Ic.Arrow)
                }
            }
            // الأمثلة: كل مجموعة بصف، و«عرض الكل» يفتح شبكة
            val ex = examples.filter { query.isBlank() || it.title.contains(query, true) || it.group.contains(query, true) }
            if (ex.isNotEmpty()) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { SectionTitle("أمثلة جاهزة للتحريك", "${ex.size}") }
                    Text("عرض الكل", color = Brand.SunnyOrange, fontWeight = FontWeight.Bold, fontSize = 14.sp,
                        modifier = Modifier.clip(RoundedCornerShape(10.dp)).clickable { exAll = "" }.padding(8.dp))
                }
                ex.groupBy { it.group }.forEach { (g, l) ->
                    Row(Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(g, fontWeight = FontWeight.Bold, fontSize = 15.sp, color = Brand.Charcoal, modifier = Modifier.weight(1f))
                        Text("الكل (${l.size})", color = Brand.SunnyOrange, fontSize = 13.sp,
                            modifier = Modifier.clip(RoundedCornerShape(10.dp)).clickable { exAll = g }.padding(6.dp))
                    }
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(l, key = { it.file }) { e ->
                            val bmp by produceState<Bitmap?>(null, e.file) { value = withContext(Dispatchers.IO) { Examples.thumb(ctx, e) } }
                            ThumbCard(e.title, e.license, bmp, Modifier.width(140.dp)) { openExample(e) }
                        }
                    }
                }
            }
            // المشاريع
            val list = entries.filter { query.isBlank() || it.name.contains(query, true) }
            SectionTitle("مشاريعي", "${list.size}")
            if (list.isEmpty()) {
                com.risha.studio.ui.Card(Modifier.fillMaxWidth()) {
                    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(if (query.isBlank()) "لا توجد مشاريع بعد" else "لا نتائج", fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                        Text("اضغط + لإنشاء مشروع، أو افتح مثالاً.", color = Brand.Muted, fontSize = 13.sp)
                    }
                }
            } else {
                list.chunked(2).forEach { row ->
                    Row(Modifier.fillMaxWidth().padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { e ->
                            val bmp = remember(e.file.path, e.modified) { store.thumb(e) }
                            ThumbCard(e.name, "مشروع رقم ${e.number} · ${fmtDate(e.modified)}", bmp, Modifier.weight(1f), onMore = { menuFor = e }) { openFile(e.file) }
                        }
                        if (row.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
            }
            Spacer(Modifier.height(30.dp))
        }
        if (busy) Box(Modifier.fillMaxSize().background(Color(0x55FFFFFF)), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = Brand.SunnyOrange) }
    }

    if (showNew) AlertDialog(onDismissRequest = { showNew = false }, confirmButton = {}, title = { Text("مشروع جديد") }, text = {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            presets.forEach { p ->
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(Brand.SoftPeach).clickable { showNew = false; newDialog = p }.padding(12.dp)) {
                    Text(p.title, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f)); Text("${p.w}×${p.h}", color = Brand.Muted)
                }
            }
        }
    })
    newDialog?.let { p ->
        var name by remember { mutableStateOf(if (p.title.contains(":") || p.title.contains("A4")) "رسمة جديدة" else p.title) }
        var fps by remember { mutableStateOf(p.fps.toString()) }
        var frames by remember { mutableStateOf(p.frames.toString()) }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { newDialog = null }, title = { Text("مشروع جديد · ${p.w}×${p.h}") }, text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(name, { name = it }, label = { Text("الاسم") }, singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(fps, { fps = it.filter(Char::isDigit).take(2) }, label = { Text("إطار/ثانية") }, singleLine = true, modifier = Modifier.weight(1f))
                    OutlinedTextField(frames, { frames = it.filter(Char::isDigit).take(4) }, label = { Text("عدد الإطارات") }, singleLine = true, modifier = Modifier.weight(1f))
                }
            }
        }, confirmButton = {
            TextButton({
                val pp = p; newDialog = null
                scope.launch {
                    busy = true
                    val r = withContext(Dispatchers.IO) { runCatching { store.create(name, pp.w, pp.h, (fps.toIntOrNull() ?: 24).coerceIn(1, 60), (frames.toIntOrNull() ?: 48).coerceIn(1, 3600)) } }
                    busy = false
                    r.onSuccess { reload(); onOpen(it) }.onFailure { message = "تعذّر إنشاء المشروع: ${it.message}" }
                }
            }) { Text("إنشاء") }
        }, dismissButton = { TextButton({ newDialog = null }) { Text("إلغاء") } })
    }
    menuFor?.let { e ->
        AlertDialog(onDismissRequest = { menuFor = null }, confirmButton = {}, title = { Text(e.name) }, text = {
            Column {
                MenuRow(Ic.Pen, "إعادة تسمية") { menuFor = null; renameFor = e }
                MenuRow(Ic.Copy, "نسخ المشروع") { menuFor = null; store.duplicate(e); reload() }
                MenuRow(Ic.Undo, "النسخ السابقة") { menuFor = null; versionsFor = e }
                MenuRow(Ic.Share, "مشاركة ملف .risha") { menuFor = null; shareFile(ctx, e.file, "application/octet-stream") }
                MenuRow(Ic.Trash, "حذف", Brand.RoosterRed) { menuFor = null; deleteFor = e }
            }
        })
    }
    if (batchOpen) {
        // التصدير بالدفعات: تختار مشاريع وصيغة، ويصدّرها وحدة ورا وحدة للمعرض
        val picked = remember { mutableStateListOf<ProjectEntry>() }
        var fmt by remember { mutableStateOf(com.risha.studio.export.Format.Mp4) }
        AlertDialog(onDismissRequest = { if (batchStatus == null) batchOpen = false }, title = { Text("تصدير بالدفعات") }, text = {
            Column(Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState())) {
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(com.risha.studio.export.Format.Mp4, com.risha.studio.export.Format.Gif, com.risha.studio.export.Format.PngSeq).forEach { f ->
                        FilterChip(fmt == f, { fmt = f }, { Text(f.ext.uppercase(), fontSize = 12.sp) })
                    }
                }
                batchStatus?.let { Text(it, color = Brand.VividPurple, fontSize = 13.sp) }
                TextButton({ if (picked.size == entries.size) picked.clear() else { picked.clear(); picked.addAll(entries) } }) { Text(if (picked.size == entries.size) "إلغاء الكل" else "اختيار الكل") }
                entries.forEach { e ->
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clickable { if (e in picked) picked.remove(e) else picked.add(e) }) {
                        Checkbox(e in picked, { if (it) picked.add(e) else picked.remove(e) })
                        Text("${e.number}. ${e.name}", maxLines = 1)
                    }
                }
            }
        }, confirmButton = {
            TextButton({
                val list = picked.toList(); val f = fmt
                scope.launch {
                    var ok = 0; val fails = ArrayList<String>()
                    list.forEachIndexed { i, e ->
                        batchStatus = "يصدّر ${i + 1} من ${list.size}: ${e.name}"
                        val r = withContext(Dispatchers.Default) {
                            runCatching {
                                val (p, _) = Project.open(e.file)
                                try { com.risha.studio.export.Exporter.exportTo(ctx, p, f, 0, 1f, false) { } } finally { p.close() }
                            }
                        }
                        if (r.isSuccess) ok++ else fails += e.name
                    }
                    batchStatus = null; batchOpen = false
                    message = "انصدّر $ok من ${list.size} للمعرض" + if (fails.isNotEmpty()) " · فشل: ${fails.joinToString("، ")}" else ""
                }
            }, enabled = picked.isNotEmpty() && batchStatus == null) { Text("صدّر (${picked.size})") }
        }, dismissButton = { TextButton({ batchOpen = false }, enabled = batchStatus == null) { Text("إغلاق") } })
    }
    versionsFor?.let { e ->
        val vs = remember(e) { com.risha.studio.engine.Versions.list(e.file) }
        val fmt = remember { java.text.SimpleDateFormat("yyyy/MM/dd  HH:mm", java.util.Locale.US) }
        AlertDialog(onDismissRequest = { versionsFor = null }, confirmButton = { TextButton({ versionsFor = null }) { Text("إغلاق") } }, title = { Text("النسخ السابقة") }, text = {
            Column {
                if (vs.isEmpty()) Text("بعد ماكو نسخ سابقة. تنحفظ نسخة تلقائياً كل ما تحفظ (مرة كل 3 دقايق، آخر 10).")
                vs.forEach { v ->
                    MenuRow(Ic.Undo, fmt.format(java.util.Date(com.risha.studio.engine.Versions.timeOf(v)))) {
                        versionsFor = null
                        runCatching { store.restoreVersion(e, v) }.onSuccess { reload(); message = "انفتحت النسخة كمشروع جديد" }.onFailure { message = "ما كدرت أرجعها: ${it.message}" }
                    }
                }
            }
        })
    }
    renameFor?.let { e ->
        var name by remember { mutableStateOf(e.name) }
        AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = { renameFor = null }, title = { Text("إعادة تسمية") }, text = { OutlinedTextField(name, { name = it }, singleLine = true) },
            confirmButton = { TextButton({ if (!store.rename(e, name)) message = "تعذّرت إعادة التسمية"; renameFor = null; reload() }) { Text("حفظ") } },
            dismissButton = { TextButton({ renameFor = null }) { Text("إلغاء") } })
    }
    deleteFor?.let { e ->
        ConfirmDialog("حذف المشروع؟", "سيُحذف «${e.name}» نهائياً من الجهاز.", "حذف", onDismiss = { deleteFor = null }) { store.delete(e); deleteFor = null; reload() }
    }
    info?.let { com.risha.studio.info.InfoScreen(it) { info = null } }
    exAll?.let { g -> ExampleGrid(examples, g, onPick = { openExample(it) }, onClose = { exAll = null }) }
    message?.let { m -> AlertDialog(onDismissRequest = { message = null }, confirmButton = { TextButton({ message = null }) { Text("حسناً") } }, text = { Text(m) }) }
    if (about) AboutDialog(onIntro = { about = false; onShowIntro() }) { about = false }
}

@Composable
private fun SectionTitle(t: String, badge: String) {
    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(t, style = MaterialTheme.typography.titleLarge, color = Brand.DeepPurple)
        Spacer(Modifier.width(8.dp))
        Text(badge, color = Brand.SunnyOrange, fontWeight = FontWeight.Bold, fontSize = 13.sp,
            modifier = Modifier.clip(RoundedCornerShape(50)).background(Color(0x22FF8A1E)).padding(horizontal = 8.dp))
    }
}

@Composable
private fun ThumbCard(title: String, sub: String, bmp: Bitmap?, modifier: Modifier, onMore: (() -> Unit)? = null, onClick: () -> Unit) {
    Column(modifier.shadow(4.dp, RoundedCornerShape(18.dp)).clip(RoundedCornerShape(18.dp)).background(Brand.Surface).clickable(onClick = onClick)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1.25f).background(Brand.SoftPeach)) {
            if (bmp != null) Image(bmp.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
            else Box(Modifier.align(Alignment.Center)) { Icon(Ic.Image, Brand.Muted, 32.dp) }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title, fontWeight = FontWeight.Bold, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = Brand.Charcoal)
                Text(sub, fontSize = 11.sp, color = Brand.Muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (onMore != null) Box(Modifier.size(32.dp).clip(CircleShape).clickable(onClick = onMore), contentAlignment = Alignment.Center) { Icon(Ic.More, Brand.Muted, 20.dp) }
        }
    }
}

@Composable
fun MenuRow(icon: Ic, text: String, tint: Color = Brand.DeepPurple, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable(onClick = onClick).padding(vertical = 12.dp, horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, tint, 20.dp); Spacer(Modifier.width(12.dp)); Text(text, color = tint, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun AboutDialog(onIntro: () -> Unit, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val credits = remember {
        buildString {
            Examples.items.groupBy { it.credit to it.license }.forEach { (c, l) -> append("• ${c.first} — ${c.second} (${l.size})\n") }
            append("• خطوط Cairo وPoppins — SIL OFL 1.1")
        }
    }
    AlertDialog(onDismissRequest = onDismiss, confirmButton = { TextButton(onDismiss) { Text("إغلاق") } }, title = { Text("عن ريشة") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text("ريشة ${runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull() ?: ""} — محرك رسم وتحريك ثنائي الأبعاد (نواة Rust + واجهة Compose).", fontSize = 14.sp)
            Spacer(Modifier.height(8.dp))
            Text("مصادر الأمثلة والخطوط:", fontWeight = FontWeight.Bold)
            Text(credits, fontSize = 13.sp, color = Brand.Muted)
            Spacer(Modifier.height(8.dp))
            TextButton(onIntro) { Text("عرض الشاشات التعريفية") }
        }
    })
}

/** مساعد ريشة: أوامر عربية تتنفذ بالمحرك (حرك مشروع رقم N، مشي، ركض، قفز...). */
@Composable
private fun AssistantCard(store: ProjectStore, onOpen: (Project) -> Unit, onMessage: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var cmdText by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var last by remember { mutableStateOf<Project?>(null) }
    var reply by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxWidth().shadow(6.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(Brand.Surface).padding(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Spark, Brand.SunnyOrange, 20.dp); Spacer(Modifier.width(6.dp))
            Text("مساعد ريشة", fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple)
        }
        Text("مثال: حرك مشروع رقم 1 وخلي الشخصية تمشي للأمام مدة 10 ثواني", fontSize = 11.sp, color = Brand.Muted)
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(cmdText, { cmdText = it }, Modifier.weight(1f), placeholder = { Text("اكتب أمرك…", fontSize = 13.sp) }, maxLines = 3)
            Spacer(Modifier.width(6.dp))
            Box(Modifier.size(44.dp).clip(CircleShape).background(if (busy) Brand.Muted else Brand.SunnyOrange).clickable(enabled = !busy && cmdText.isNotBlank()) {
                val plan = com.risha.studio.assistant.RishaAssistant.parse(cmdText)
                if (plan == null) { reply = "ما فهمت الحركة المطلوبة. الحركات: مشي، ركض، مشي بمكانه، قفز، تلويح، تنفس، هز الراس، هز الذيل، رفرفة، نط، قعدة، درج، رقص، ياخذ غرض من الأرض، وقوع، گومة من الأرض."; return@clickable }
                busy = true; reply = com.risha.studio.assistant.RishaAssistant.describe(plan) + "… جاري التنفيذ"
                scope.launch {
                    val r = withContext(Dispatchers.IO) { runCatching { com.risha.studio.assistant.RishaAssistant.run(plan, store, null) }.getOrElse { com.risha.studio.assistant.RishaAssistant.Result(false, "خطأ: ${it.message}") } }
                    busy = false
                    reply = com.risha.studio.assistant.RishaAssistant.describe(plan) + "\n" + r.text
                    last?.takeIf { it !== r.project }?.close()
                    last = r.project
                    onMessage("")
                }
            }, contentAlignment = Alignment.Center) { Icon(Ic.Arrow, Color.White, 20.dp) }
        }
        reply?.let {
            Text(it, fontSize = 12.sp, color = Brand.Charcoal, modifier = Modifier.padding(top = 6.dp))
            last?.let { p -> TextButton({ last = null; onOpen(p) }) { Text("افتح المشروع وشوف الحركة") } }
        }
    }
}

private fun fmtDate(t: Long) = SimpleDateFormat("d MMM، HH:mm", Locale("ar")).format(Date(t))

fun shareFile(ctx: android.content.Context, f: java.io.File, mime: String) {
    val share = java.io.File(ctx.cacheDir, "share").apply { mkdirs() }
    val tmp = java.io.File(share, f.name).also { f.copyTo(it, overwrite = true) }
    val uri = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", tmp)
    val i = android.content.Intent(android.content.Intent.ACTION_SEND).setType(mime).putExtra(android.content.Intent.EXTRA_STREAM, uri)
        .addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
    ctx.startActivity(android.content.Intent.createChooser(i, "مشاركة"))
}


/** كل الأمثلة بشبكة، مع تبويب للمجموعات وبحث بالاسم. */
@Composable
fun ExampleGrid(all: List<Example>, start: String, onPick: (Example) -> Unit, onClose: () -> Unit) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    var q by remember { mutableStateOf("") }
    var g by remember { mutableStateOf(start) }
    val groups = remember(all) { all.map { it.group }.distinct() }
    com.risha.studio.ui.Dialog(onClose, androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        ExampleGridContent(all, g, { g = it }, q, { q = it }, groups, onPick, onClose, ctx)
    }
}

@Composable
fun ExampleGridContent(all: List<Example>, g: String, setG: (String) -> Unit, q: String, setQ: (String) -> Unit, groups: List<String>,
                       onPick: (Example) -> Unit, onClose: () -> Unit, ctx: android.content.Context) {
    run {
        Column(Modifier.fillMaxSize().background(Brand.Cream).padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("أمثلة جاهزة للتحريك", fontWeight = FontWeight.ExtraBold, fontSize = 20.sp, color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                Text("إغلاق", color = Brand.SunnyOrange, fontWeight = FontWeight.Bold, modifier = Modifier.clickable { onClose() }.padding(8.dp))
            }
            Text("كل مثال مشروع حقيقي بطبقاته وحركته؛ يفتح كمشروع عادي تعدّله وتصدّره.", color = Brand.Muted, fontSize = 12.sp)
            OutlinedTextField(q, setQ, Modifier.fillMaxWidth().padding(vertical = 8.dp), singleLine = true, placeholder = { Text("ابحث: القطة، المطر، الصاروخ…") })
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(bottom = 8.dp)) {
                items(listOf("") + groups, key = { "g$it" }) { k ->
                    val on = k == g
                    Text(if (k.isEmpty()) "الكل" else k, color = if (on) Color.White else Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 13.sp,
                        modifier = Modifier.clip(RoundedCornerShape(50)).background(if (on) Brand.DeepPurple else Color(0x14000000)).clickable { setG(k) }.padding(horizontal = 12.dp, vertical = 6.dp))
                }
            }
            val list = all.filter { (g.isEmpty() || it.group == g) && (q.isBlank() || it.title.contains(q.trim(), true)) }
            androidx.compose.foundation.lazy.grid.LazyVerticalGrid(androidx.compose.foundation.lazy.grid.GridCells.Adaptive(140.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(list.size, key = { list[it].file }) { i ->
                    val e = list[i]
                    val bmp by produceState<Bitmap?>(null, e.file) { value = withContext(Dispatchers.IO) { Examples.thumb(ctx, e) } }
                    ThumbCard(e.title, e.group, bmp, Modifier.fillMaxWidth()) { onPick(e) }
                }
            }
        }
    }
}

/** اسم الملف كما يعرضه مدير الملفات (حتى نعرف امتداده). */
internal fun displayName(ctx: android.content.Context, uri: Uri): String? = runCatching {
    ctx.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) c.getString(0) else null
    }
}.getOrNull()
