package com.risha.studio.home

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Dialog
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.engine.Project
import com.risha.studio.ui.Brand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

private val transitions = listOf("cut" to "قطع", "fade" to "تلاشي للأسود", "dissolve" to "ذوبان", "wipe" to "مسح")

/** محرّر الفيديو (المونتاج): مشاهد من مشاريعك + بطاقات عنوان، بانتقالات ونصوص وموسيقى، ويطلع فيلم واحد. */
@Composable
fun MontageScreen(store: ProjectStore, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var m by remember { mutableStateOf(Montage.load(ctx)) }
    var adding by remember { mutableStateOf(false) }
    var progress by remember { mutableStateOf<Float?>(null) }
    var msg by remember { mutableStateOf<String?>(null) }
    var open by remember { mutableStateOf(-1) }
    fun update(nm: Montage) { m = nm; Montage.save(ctx, nm) }
    fun setItem(i: Int, it: MontageItem) = update(m.copy(items = m.items.toMutableList().also { l -> l[i] = it }))
    val musicPick = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) scope.launch {
            val f = withContext(Dispatchers.IO) { runCatching {
                val out = File(Montage.dir(ctx), "music_${System.currentTimeMillis()}")
                ctx.contentResolver.openInputStream(uri)!!.use { i -> out.outputStream().use { i.copyTo(it) } }
                com.risha.studio.export.AudioMix.decode(out); out
            } }
            f.onSuccess { update(m.copy(music = it.absolutePath)); msg = "انضافت الموسيقى" }.onFailure { msg = "ما كدرت أقرا الصوت: ${it.message}" }
        }
    }
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize(), color = Brand.Cream) {
            Column(Modifier.padding(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("محرّر الفيديو", fontWeight = FontWeight.ExtraBold, fontSize = 20.sp, color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                    TextButton(onClose, enabled = progress == null) { Text("سكّر") }
                }
                val secs = m.totalFrames() / m.fps.toFloat()
                Text("${m.items.size} عنصر · ${"%.1f".format(secs)} ثانية · ${m.width}×${m.height}", fontSize = 12.sp, color = Brand.Muted)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(Triple(1280, 720, "720p"), Triple(1920, 1080, "1080p"), Triple(2560, 1440, "2K"), Triple(3840, 2160, "4K"), Triple(1080, 1920, "طولي 1080")).forEach { (w, h, l) ->
                        FilterChip(m.width == w && m.height == h, { update(m.copy(width = w, height = h)) }, { Text(l, fontSize = 12.sp) })
                    }
                    listOf(24, 30).forEach { f -> FilterChip(m.fps == f, { update(m.copy(fps = f)) }, { Text("$f إ/ث", fontSize = 12.sp) }) }
                }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Button({ adding = true }) { Text("+ مشهد من مشروع") }
                    OutlinedButton({ update(m.copy(items = m.items + MontageItem("card", title = "عنوان", transition = if (m.items.isEmpty()) "cut" else "fade"))) }) { Text("+ بطاقة عنوان") }
                    OutlinedButton({ musicPick.launch("audio/*") }) { Text(if (m.music == null) "+ موسيقى" else "غيّر الموسيقى") }
                    if (m.music != null) TextButton({ update(m.copy(music = null)) }) { Text("شيل الموسيقى", color = Brand.RoosterRed) }
                }
                if (m.music != null) Slider(m.musicVolume, { update(m.copy(musicVolume = it)) }, valueRange = 0f..1f)
                LazyColumn(Modifier.weight(1f).padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    itemsIndexed(m.items) { i, it ->
                        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Brand.Surface).clickable { open = if (open == i) -1 else i }.padding(10.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text("${i + 1}. " + if (it.kind == "card") "بطاقة: ${it.title}" else "مشهد: ${it.title}", fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f), maxLines = 1)
                                Text("${"%.1f".format(it.outFrames(m.fps) / m.fps.toFloat())}ث", fontSize = 11.sp, color = Brand.Muted)
                            }
                            if (i > 0) Text("الدخول: " + (transitions.firstOrNull { t -> t.first == it.transition }?.second ?: it.transition), fontSize = 11.sp, color = Brand.VividPurple)
                            if (open == i) {
                                if (it.kind == "card") {
                                    OutlinedTextField(it.title, { v -> setItem(i, it.copy(title = v)) }, Modifier.fillMaxWidth(), label = { Text("النص") })
                                    Text("المدة ${"%.1f".format(it.seconds)} ثانية", fontSize = 12.sp)
                                    Slider(it.seconds, { v -> setItem(i, it.copy(seconds = (v * 2).toInt() / 2f)) }, valueRange = 0.5f..8f)
                                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        listOf(0xFF2B2333.toInt() to "داكن", 0xFF9B2C7A.toInt() to "بنفسجي", 0xFFF59E0B.toInt() to "برتقالي", 0xFF000000.toInt() to "أسود", 0xFF1E6FB8.toInt() to "أزرق").forEach { (c, n) ->
                                            FilterChip(it.bg == c, { setItem(i, it.copy(bg = c)) }, { Text(n, fontSize = 11.sp) })
                                        }
                                    }
                                } else {
                                    val last = if (it.to < 0) it.frames - 1 else it.to
                                    Text("من الإطار ${it.from + 1} لـ ${last + 1} (من ${it.frames})", fontSize = 12.sp)
                                    RangeSlider(it.from.toFloat()..last.toFloat(), { r -> setItem(i, it.copy(from = r.start.toInt(), to = r.endInclusive.toInt())) },
                                        valueRange = 0f..(it.frames - 1).coerceAtLeast(1).toFloat())
                                    OutlinedTextField(it.caption, { v -> setItem(i, it.copy(caption = v)) }, Modifier.fillMaxWidth(), label = { Text("نص تحت (ترجمة/حوار)") })
                                }
                                if (i > 0) {
                                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        transitions.forEach { (k, n) -> FilterChip(it.transition == k, { setItem(i, it.copy(transition = k)) }, { Text(n, fontSize = 11.sp) }) }
                                    }
                                    if (it.transition != "cut") { Text("طول الانتقال ${it.transFrames} إطار", fontSize = 12.sp); Slider(it.transFrames.toFloat(), { v -> setItem(i, it.copy(transFrames = v.toInt())) }, valueRange = 2f..48f) }
                                }
                                Row {
                                    TextButton({ if (i > 0) { update(m.copy(items = m.items.toMutableList().also { l -> l[i] = m.items[i - 1]; l[i - 1] = it })); open = i - 1 } }, enabled = i > 0) { Text("↑ قبل") }
                                    TextButton({ if (i < m.items.size - 1) { update(m.copy(items = m.items.toMutableList().also { l -> l[i] = m.items[i + 1]; l[i + 1] = it })); open = i + 1 } }, enabled = i < m.items.size - 1) { Text("↓ بعد") }
                                    TextButton({ update(m.copy(items = m.items.filterIndexed { k, _ -> k != i })); open = -1 }) { Text("شيله", color = Brand.RoosterRed) }
                                }
                            }
                        }
                    }
                }
                progress?.let { LinearProgressIndicator(progress = { it }, Modifier.fillMaxWidth()) }
                msg?.let { Text(it, fontSize = 12.sp, color = Brand.DeepPurple) }
                Button({
                    progress = 0f; msg = null
                    scope.launch {
                        val r = withContext(Dispatchers.Default) { runCatching {
                            val f = MontageExport.export(ctx, m) { p -> progress = p }
                            f to MontageExport.publish(ctx, f)
                        } }
                        progress = null
                        r.onSuccess { (f, uri) ->
                            msg = (if (uri != null) "انحفظ الفيلم بالأفلام/Risha: ${f.name}" else "انعمل الفيلم: ${f.name}") + (MontageExport.lastNote?.let { "\n$it" } ?: "")
                            runCatching<Unit> { shareFile(ctx, f, "video/mp4") }
                        }.onFailure { msg = "فشل: ${it.message}" }
                    }
                }, Modifier.fillMaxWidth(), enabled = progress == null && m.items.isNotEmpty()) { Text("صدّر الفيلم") }
            }
        }
    }
    if (adding) Dialog({ adding = false }) {
        Surface(shape = RoundedCornerShape(18.dp)) {
            Column(Modifier.padding(12.dp).heightIn(max = 480.dp)) {
                Text("اختار مشروع", fontWeight = FontWeight.Bold, fontSize = 16.sp)
                LazyColumn {
                    itemsIndexed(store.list()) { _, e ->
                        Text(e.name, Modifier.fillMaxWidth().clickable {
                            adding = false
                            scope.launch {
                                val r = withContext(Dispatchers.IO) { runCatching { val p = Project.open(e.file).first; try { p.summary.let { s -> s.frames to s.fps } } finally { p.close() } } }
                                r.onSuccess { (fr, fps) -> update(m.copy(items = m.items + MontageItem("scene", e.file.absolutePath, e.name, 0, -1, fr, fps, if (m.items.isEmpty()) "cut" else "dissolve"))) }
                                    .onFailure { msg = "ما انفتح المشروع: ${it.message}" }
                            }
                        }.padding(vertical = 10.dp))
                    }
                }
            }
        }
    }
}
