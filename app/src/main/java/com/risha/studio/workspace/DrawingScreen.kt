package com.risha.studio.workspace

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.ui.Brand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.InputStream

/** الرسمة بعد القص ومفاصلها (نقاط بإحداثيات الصورة). */
class DrawingScan(val image: Bitmap, val joints: List<Offset>, val sure: Float)

private val LINKS = listOf(0 to 1, 1 to 2, 1 to 3, 3 to 4, 4 to 5, 1 to 6, 6 to 7, 7 to 8, 2 to 9, 9 to 10, 10 to 11, 2 to 12, 12 to 13, 13 to 14)
private val NAMES = listOf("الراس", "الرگبة", "الورچ", "الكتف", "الكوع", "الإيد", "الكتف", "الكوع", "الإيد", "الفخذ", "الركبة", "القدم", "الفخذ", "الركبة", "القدم")

/** القص يصير بمشروع مؤقت: صورة الورقة الكبيرة ما تنخزن بمشروع المستخدم. */
fun scanDrawing(photo: Bitmap): DrawingScan {
    val p = Project.create("مؤقت", 640, 640, 24, 1, null)
    try {
        val r = p.call("drawing_scan", obj("asset" to p.addImageAsset("ورقة", photo))) as JSONObject
        val j = r.getJSONArray("joints")
        return DrawingScan(p.bitmap(r.getLong("asset"))!!.copy(Bitmap.Config.ARGB_8888, false), (0 until j.length()).map { j.getJSONObject(it).let { q -> Offset(q.getDouble("x").toFloat(), q.getDouble("y").toFloat()) } }, r.getDouble("sure").toFloat())
    } finally { p.close() }
}

/** يبني الشخصية بالمشروع، ويا مشية إذا طلبها. تراجع واحد يرجع كلشي. */
fun buildDrawing(st: WorkState, scan: DrawingScan, joints: List<Offset>, motion: String?) {
    val p = st.project
    val asset = p.addImageAsset("رسمتي", scan.image)
    p.begin()
    try {
        val r = p.call("drawing_build", obj("asset" to asset, "name" to "رسمتي", "joints" to JSONArray(joints.map { JSONObject().put("x", it.x.toDouble()).put("y", it.y.toDouble()) }))) as JSONObject
        if (motion != null) {
            val need = (st.frame.toInt() + p.summary.fps * 3).coerceAtLeast(p.summary.frames)
            if (need > p.summary.frames) p.exec(com.risha.studio.engine.cmd("set_doc", "frames" to need))
            p.call("apply_preset", obj("name" to motion, "from" to st.frame.toInt(), "to" to need - 1, "who" to "#${r.getLong("root")}"))
        }
        p.commit(); st.layerId = r.getLong("layer")
    } catch (e: Throwable) { p.rollback(); throw e }
}

/** يقرا الصورة بحجم معقول وبوقفتها الصحيحة (الجوال يخزن الدوران كمعلومة مو بالصورة). */
internal fun readPhoto(open: () -> InputStream?): Bitmap? {
    val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }; open()?.use { BitmapFactory.decodeStream(it, null, o) }
    var ss = 1; while (maxOf(o.outWidth, o.outHeight) / ss > 2000) ss *= 2
    val b = open()?.use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = ss }) } ?: return null
    val rot = runCatching { open()?.use { android.media.ExifInterface(it).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1) } }.getOrNull()
    return turned(b, when (rot) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f })
}
internal fun turned(b: Bitmap, a: Float) = if (a == 0f) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postRotate(a) }, true)

/** من الورقة للحركة: صوّر رسمتك، صحح مفاصلها بإصبعك، وتصير شخصية بعظام. */
@Composable
fun DrawingScreen(st: WorkState, onClose: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    var photo by remember { mutableStateOf<Bitmap?>(null) }
    var scan by remember { mutableStateOf<DrawingScan?>(null) }
    val joints = remember { mutableStateListOf<Offset>() }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf("ارسم شخصية واگفة على ورقة فاتحة بقلم غامگ، إيديها ورجليها بعيدات عن جسمها، وصوّرها بضوه زين.") }
    fun work(b: Bitmap?) { busy = true; note = "دا أقص الرسمة من الورقة وألگي مفاصلها…"; scope.launch {
        val r = withContext(Dispatchers.Default) { runCatching { scanDrawing(b ?: error("ما گدرت أقرا الصورة")) } }
        busy = false; photo = b ?: photo
        r.onSuccess { scan = it; joints.clear(); joints.addAll(it.joints); note = if (it.sure < 0.9f) "بعض الأطراف ما بانت، فقدّرت مكانها. اسحب النقاط لمكانها الصحيح." else "لگيت المفاصل. إذا نقطة مو بمكانها اسحبها بإصبعك." }
            .onFailure { scan = null; note = it.message ?: "ما زبطت" }
    } }
    fun load(open: () -> InputStream?) { busy = true; scope.launch { work(withContext(Dispatchers.IO) { runCatching { readPhoto(open) }.getOrNull() }) } }
    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { u -> if (u != null) load { ctx.contentResolver.openInputStream(u) } }
    val file = remember { File(ctx.cacheDir, "share").apply { mkdirs() }.resolve("drawing.jpg") }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> if (ok) load { file.inputStream() } }
    fun build(motion: String?) { val s = scan ?: return; busy = true; val js = joints.toList(); scope.launch {
        val r = withContext(Dispatchers.Default) { runCatching { buildDrawing(st, s, js, motion) } }
        busy = false; st.touch(); r.onSuccess { st.message = if (motion == null) "رسمتك صارت شخصية بعظام. جرب عليها الحركات الجاهزة أو الكاميرا." else "رسمتك تمشي! دوس تشغيل."; onClose() }.onFailure { note = "ما زبطت: ${it.message}" }
    } }
    Dialog({ if (!busy) onClose() }, DialogProperties(usePlatformDefaultWidth = false)) {
        DrawingPanel(scan, joints, busy, note, photo != null,
            onCamera = { runCatching { camera.launch(androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", file)) }.onFailure { note = "ماكو تطبيق كاميرا بالجوال" } },
            onGallery = { gallery.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) },
            onTurn = { photo?.let { work(turned(it, 90f)) } }, onBuild = ::build, onClose = onClose)
    }
}

@Composable
fun DrawingPanel(scan: DrawingScan?, joints: MutableList<Offset>, busy: Boolean, note: String, hasPhoto: Boolean, onCamera: () -> Unit, onGallery: () -> Unit, onTurn: () -> Unit, onBuild: (String?) -> Unit, onClose: () -> Unit) {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        BoxWithConstraints {
            val wide = maxWidth > maxHeight
            val picture: @Composable (Modifier) -> Unit = { m -> Box(m.clip(RoundedCornerShape(16.dp)).background(Color(0xFFFFE3EC)), contentAlignment = Alignment.Center) { if (scan != null) JointPicture(scan.image, joints, Modifier.fillMaxSize()) else Text("هنا تطلع رسمتك", color = Brand.Muted) } }
            val controls: @Composable (Modifier) -> Unit = { m -> Column(m.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) { Text("رسمتك تتحرك", Modifier.weight(1f), fontWeight = FontWeight.ExtraBold, fontSize = 18.sp); TextButton(onClose, enabled = !busy) { Text("إغلاق") } }
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                Text(note, fontSize = 13.sp, color = Brand.Muted)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { OutlinedButton(onCamera, enabled = !busy) { Text("صوّر الرسمة") }; OutlinedButton(onGallery, enabled = !busy) { Text("من المعرض") } }
                if (hasPhoto) TextButton(onTurn, enabled = !busy) { Text("لف الصورة") }
                if (scan != null) { Button({ onBuild("walk") }, Modifier.fillMaxWidth(), enabled = !busy) { Text("سوّيها شخصية وخليها تمشي") }; OutlinedButton({ onBuild(null) }, Modifier.fillMaxWidth(), enabled = !busy) { Text("شخصية بعظام بدون حركة") } }
            } }
            if (wide) Row(Modifier.fillMaxSize().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) { picture(Modifier.weight(1.4f).fillMaxHeight()); controls(Modifier.weight(1f).fillMaxHeight()) }
            else Column(Modifier.fillMaxSize().padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) { picture(Modifier.weight(1f).fillMaxWidth()); controls(Modifier.heightIn(max = 300.dp)) }
        }
    }
}

@Composable
private fun JointPicture(image: Bitmap, joints: MutableList<Offset>, modifier: Modifier) {
    val pic = remember(image) { image.asImageBitmap() }
    var held by remember { mutableIntStateOf(-1) }
    fun fit(w: Float, h: Float): Triple<Float, Float, Float> { val k = minOf(w * 0.94f / image.width, h * 0.94f / image.height); return Triple(k, (w - image.width * k) / 2, (h - image.height * k) / 2) }
    Canvas(modifier.pointerInput(image) {
        val reach = 40.dp.toPx()
        detectDragGestures(onDragStart = { p -> val (k, x, y) = fit(size.width.toFloat(), size.height.toFloat())
            held = joints.indices.minByOrNull { (joints[it] * k + Offset(x, y) - p).getDistance() }?.takeIf { (joints[it] * k + Offset(x, y) - p).getDistance() < reach } ?: -1 },
            onDragEnd = { held = -1 }, onDragCancel = { held = -1 }) { c, d -> if (held >= 0) { c.consume(); val k = fit(size.width.toFloat(), size.height.toFloat()).first
                val q = joints[held] + d / k; joints[held] = Offset(q.x.coerceIn(0f, image.width.toFloat()), q.y.coerceIn(0f, image.height.toFloat())) } }
    }) {
        val (k, x, y) = fit(size.width, size.height); val o = Offset(x, y)
        drawImage(pic, dstOffset = IntOffset(x.toInt(), y.toInt()), dstSize = IntSize((image.width * k).toInt(), (image.height * k).toInt()))
        if (joints.size == NAMES.size) {
            LINKS.forEach { (a, b) -> drawLine(Color(0xB3F43D4E), joints[a] * k + o, joints[b] * k + o, 3.dp.toPx(), StrokeCap.Round) }
            joints.forEachIndexed { i, j -> val p = j * k + o; val r = if (i == held) 11.dp.toPx() else 7.dp.toPx(); drawCircle(Color.White, r + 2.dp.toPx(), p); drawCircle(if (i == held) Color(0xFFFF8A1E) else Color(0xFF5B2A86), r, p) }
        }
    }
}
