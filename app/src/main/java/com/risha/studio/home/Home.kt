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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.animation.togetherWith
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
    var tab by androidx.compose.runtime.saveable.rememberSaveable { mutableIntStateOf(0) }
    if (tab != 0) androidx.activity.compose.BackHandler { tab = 0 }
    fun tryLesson() {
        val e = Examples.items.firstOrNull { it.file == com.risha.studio.workspace.Lesson.EXAMPLE } ?: return
        scope.launch {
            busy = true
            val r = withContext(Dispatchers.IO) { runCatching { store.import(Examples.bytes(ctx, e), "درس ريشة").first.also { com.risha.studio.workspace.Lesson.prepare(it) } } }
            busy = false
            r.onSuccess { com.risha.studio.workspace.Lesson.want(); reload(); onOpen(it) }.onFailure { message = "تعذّر فتح المثال: ${it.message}" }
        }
    }
    Column(Modifier.fillMaxSize().background(Brand.Cream).systemBarsPadding()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            androidx.compose.animation.AnimatedContent(tab, transitionSpec = {
                val d = if (targetState > initialState) -1 else 1
                (androidx.compose.animation.slideInHorizontally(androidx.compose.animation.core.tween(260)) { d * it / 10 } + androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(220))) togetherWith
                    androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(120))
            }, label = "tab") { t ->
                when (t) {
                    0 -> HomeTab(store, entries, query, { query = it }, onAbout = { about = true }, onBatch = { batchOpen = true }, onSettings = { info = "settings" }, onNew = { showNew = true },
                        onPreset = { newDialog = it }, onImport = { importer.launch(arrayOf("*/*")) }, onOpen = { openFile(it.file) }, onMenu = { menuFor = it }, goto = { tab = it }, onExample = { openExample(it) })
                    1 -> { var q by remember { mutableStateOf("") }; var g by remember { mutableStateOf("") }
                        ExampleGridContent(examples, g, { g = it }, q, { q = it }, remember(examples) { examples.map { it.group }.distinct() }, { openExample(it) }, null, ctx) }
                    2 -> com.risha.studio.market.MarketScreen(store)
                    3 -> com.risha.studio.film.FilmsTab(store)
                    else -> com.risha.studio.learn.LearnScreen { tryLesson() }
                }
            }
            if (busy) Box(Modifier.fillMaxSize().background(Brand.Cream.copy(alpha = 0.6f)), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = Brand.SunnyOrange) }
        }
        NavBar(tab) { tab = it }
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

private val tabs = listOf(Ic.Home to "الرئيسية", Ic.Card3 to "الأمثلة", Ic.Store to "الفنانين", Ic.Film to "الفيديو", Ic.Learn to "تعلّم")

/** الشريط الأسفل: مؤشر واحد يتزحلق بين الأقسام. */
@Composable
private fun NavBar(tab: Int, go: (Int) -> Unit) = BoxWithConstraints(Modifier.fillMaxWidth().background(Brand.Card).drawBehind { drawLine(Brand.Line, androidx.compose.ui.geometry.Offset.Zero, androidx.compose.ui.geometry.Offset(size.width, 0f), 1.dp.toPx()) }.padding(horizontal = 8.dp)) {
    val w = maxWidth / tabs.size
    val x by androidx.compose.animation.core.animateDpAsState(w * tab, androidx.compose.animation.core.spring(0.72f, 420f), label = "nav")
    Box(Modifier.offset(x = x).width(w).padding(horizontal = 8.dp, vertical = 7.dp).height(32.dp).clip(feather(14)).background(Brand.SunnyOrange))
    Row(Modifier.fillMaxWidth()) { tabs.forEachIndexed { i, (ic, l) ->
        val on = i == tab; val c by androidx.compose.animation.animateColorAsState(if (on) Color.White else Brand.Muted, label = "c")
        Column(Modifier.weight(1f).height(62.dp).clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, null, role = androidx.compose.ui.semantics.Role.Tab) { go(i) }.semantics { selected = on; contentDescription = "قسم $l" }, horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.padding(top = 12.dp).size(22.dp)) { Icon(ic, c, 22.dp) }
            Text(l, fontSize = 11.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium, color = if (on) Brand.DeepPurple else Brand.Muted, modifier = Modifier.padding(top = 6.dp), maxLines = 1)
        }
    } }
}

@Composable
private fun HomeTab(store: ProjectStore, entries: List<ProjectEntry>, query: String, setQuery: (String) -> Unit, onAbout: () -> Unit, onBatch: () -> Unit, onSettings: () -> Unit, onNew: () -> Unit,
                    onPreset: (Preset) -> Unit, onImport: () -> Unit, onOpen: (ProjectEntry) -> Unit, onMenu: (ProjectEntry) -> Unit, goto: (Int) -> Unit, onExample: (Example) -> Unit) {
    val ctx = LocalContext.current
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
        Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(R.drawable.brand_icon), "عن ريشة", Modifier.size(42.dp).clip(feather(14)).clickable(onClick = onAbout))
            Spacer(Modifier.width(10.dp)); BrandWordmark(24); Spacer(Modifier.width(8.dp)); com.risha.studio.ui.BlinkingR(28.dp)
            Spacer(Modifier.weight(1f))
            ToolButton(Ic.Export, "تصدير بالدفعات", tint = Brand.DeepPurple, onClick = onBatch)
            ToolButton(Ic.Settings, "إعدادات", tint = Brand.DeepPurple, onClick = onSettings)
        }
        Spacer(Modifier.height(14.dp))
        // لوح الرسم: كل زر ينشئ مشروع حقيقي أو يفتح الاستيراد
        Column(Modifier.fillMaxWidth().clip(feather(28)).background(Brand.Ink).padding(18.dp)) {
            PegStrip(Modifier.align(Alignment.CenterHorizontally), Color(0x55FFFFFF))
            Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("شنو ترسم اليوم؟", style = MaterialTheme.typography.headlineMedium, color = Color.White, modifier = Modifier.weight(1f))
                Box(Modifier.size(46.dp).press(onClick = onNew).semantics { contentDescription = "مشروع جديد" }.clip(feather(16)).background(Brand.Yolk), contentAlignment = Alignment.Center) { Icon(Ic.Plus, Brand.Ink, 24.dp) }
            }
            Spacer(Modifier.height(14.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Start(Ic.Brush, "رسم جديد", Modifier.weight(1f)) { onPreset(presets[0]) }
                Start(Ic.Bone, "شخصية بالعظام", Modifier.weight(1f)) { onPreset(presets[1].copy(title = "شخصية")) }
                Start(Ic.Frames, "إطار بإطار", Modifier.weight(1f)) { onPreset(presets[2].copy(title = "تحريك", fps = 12, frames = 24)) }
                Start(Ic.Folder, "استيراد", Modifier.weight(1f)) { onImport() }
            }
        }
        Spacer(Modifier.height(10.dp))
        // المحرك الثاني
        Row(Modifier.fillMaxWidth().press { ctx.startActivity(android.content.Intent(ctx, com.risha.bud.MainActivity::class.java)) }.clip(feather(20)).background(Brand.DeepPurple).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Bone, Brand.Yolk, 28.dp); Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text("بُعد", color = Color.White, style = TextStyle(fontFamily = Display, fontSize = 19.sp))
                Text("محرك ثلاثي الأبعاد: نحت وتلوين وعظام وتحريك وفيزياء", color = Color.White, fontSize = 13.sp)
            }
        }
        Spacer(Modifier.height(14.dp))
        Row(Modifier.fillMaxWidth().height(48.dp).clip(feather(16)).background(Brand.Surface).border(1.dp, Brand.Line, feather(16)).padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Search, Brand.Muted, 20.dp); Spacer(Modifier.width(8.dp))
            Box(Modifier.weight(1f)) {
                if (query.isEmpty()) Text("ابحث في مشاريعك والأمثلة", color = Brand.Muted, fontSize = 14.sp)
                BasicTextField(query, setQuery, singleLine = true, textStyle = TextStyle(fontFamily = Cairo, fontSize = 15.sp, color = Brand.Charcoal), cursorBrush = androidx.compose.ui.graphics.SolidColor(Brand.SunnyOrange), modifier = Modifier.fillMaxWidth())
            }
            if (query.isNotEmpty()) Box(Modifier.clickable { setQuery("") }) { Icon(Ic.Close, Brand.Muted, 18.dp) }
        }
        // نتائج الأمثلة تظهر بالبحث بس؛ الأمثلة كلها بقسمها
        if (query.isNotBlank()) {
            val ex = Examples.items.filter { it.title.contains(query.trim(), true) || it.group.contains(query.trim(), true) }
            if (ex.isNotEmpty()) { SectionTitle("من الأمثلة", "${ex.size}")
                LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) { items(ex, key = { it.file }) { e ->
                    val bmp by produceState<Bitmap?>(null, e.file) { value = withContext(Dispatchers.IO) { Examples.thumb(ctx, e) } }
                    ThumbCard(e.title, e.group, bmp, Modifier.width(140.dp)) { onExample(e) } } } }
        }
        var learn by remember { mutableStateOf(!com.risha.studio.workspace.Lesson.done(ctx)) }
        if (learn && query.isBlank()) Row(Modifier.fillMaxWidth().padding(top = 14.dp).press { goto(4) }.clip(feather(20)).background(Brand.Yolk).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Learn, Brand.Ink, 28.dp); Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text("شوف الدرس: راس الثعلب", color = Brand.Ink, style = TextStyle(fontFamily = Display, fontSize = 19.sp))
                Text("من أول خط لحد ما يرمش ويلتفت", color = Brand.Ink, fontSize = 13.sp)
            }
            Box(Modifier.clip(CircleShape).clickable { com.risha.studio.workspace.Lesson.finish(ctx); learn = false }.semantics { contentDescription = "سكّر" }.padding(10.dp)) { Icon(Ic.Close, Brand.Ink, 18.dp) }
        }
        val list = entries.filter { query.isBlank() || it.name.contains(query, true) }
        SectionTitle("مشاريعي", "${list.size}")
        if (list.isEmpty()) Column(Modifier.fillMaxWidth().clip(feather(20)).border(1.dp, Brand.Line, feather(20)).padding(20.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(if (query.isBlank()) "لا توجد مشاريع بعد" else "لا نتائج", fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
            Text("ابدأ من اللوح فوگ، أو افتح مثالاً من قسم الأمثلة.", color = Brand.Muted, fontSize = 13.sp)
        } else list.chunked(2).forEach { row ->
            Row(Modifier.fillMaxWidth().padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { e ->
                    val bmp by produceState<Bitmap?>(null, e.file.path, e.modified) { value = withContext(Dispatchers.IO) { store.thumb(e) } }
                    ThumbCard(e.name, "مشروع رقم ${e.number} · ${fmtDate(e.modified)}", bmp, Modifier.weight(1f), onMore = { onMenu(e) }) { onOpen(e) }
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun Start(ic: Ic, l: String, modifier: Modifier, go: () -> Unit) = Column(modifier.press(onClick = go).clip(feather(16)).background(Color(0xFF2A3644)).padding(vertical = 12.dp, horizontal = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
    Icon(ic, Brand.Yolk, 24.dp); Spacer(Modifier.height(6.dp)); Text(l, color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
}

@Composable
private fun SectionTitle(t: String, badge: String) {
    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(t, style = MaterialTheme.typography.titleLarge, color = Brand.DeepPurple)
        Spacer(Modifier.width(8.dp))
        Text(badge, color = Brand.SunnyOrange, fontWeight = FontWeight.Bold, fontSize = 13.sp,
            modifier = Modifier.clip(RoundedCornerShape(50)).background(Color(0x22DC3A30)).padding(horizontal = 8.dp))
    }
}

@Composable
private fun ThumbCard(title: String, sub: String, bmp: Bitmap?, modifier: Modifier, onMore: (() -> Unit)? = null, onClick: () -> Unit) {
    Column(modifier.press(onClick = onClick).clip(feather(18)).background(Brand.Surface).border(1.dp, Brand.Line, feather(18))) {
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
            append("• خطوط Lalezar وIBM Plex Sans Arabic وCairo وPoppins — SIL OFL 1.1")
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

private fun fmtDate(t: Long) = SimpleDateFormat("d MMM، HH:mm", if (com.risha.studio.ui.Lang.english) Locale.ENGLISH else Locale("ar")).format(Date(t))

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
                       onPick: (Example) -> Unit, onClose: (() -> Unit)?, ctx: android.content.Context) {
    run {
        Column(Modifier.fillMaxSize().background(Brand.Cream).padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("قسم الأمثلة", style = MaterialTheme.typography.headlineLarge, color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                if (onClose != null) Text("إغلاق", color = Brand.SunnyOrange, fontWeight = FontWeight.Bold, modifier = Modifier.clickable { onClose() }.padding(8.dp))
            }
            Text("مجاني كله. كل مثال مشروع حقيقي بطبقاته وحركته؛ يفتح كمشروع عادي تعدّله وتصدّره.", color = Brand.Muted, fontSize = 12.sp)
            OutlinedTextField(q, setQ, Modifier.fillMaxWidth().padding(vertical = 8.dp), singleLine = true, placeholder = { Text("ابحث: القطة، المطر، الصاروخ…") })
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(bottom = 8.dp)) {
                items(listOf("") + groups, key = { "g$it" }) { k ->
                    val on = k == g
                    Text(if (k.isEmpty()) "الكل" else k, color = if (on) Brand.Cream else Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 13.sp,
                        modifier = Modifier.clip(RoundedCornerShape(50)).background(if (on) Brand.DeepPurple else Brand.Surface).clickable { setG(k) }.padding(horizontal = 12.dp, vertical = 6.dp))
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
