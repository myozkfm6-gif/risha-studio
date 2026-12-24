package com.risha.studio.workspace

import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Dialog
import com.risha.studio.engine.PointTracker
import com.risha.studio.ui.Brand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** إطارات فيديو مرجعي مقصوصة على عدد إطارات المشروع وسرعته. */
private class VideoClip(val frames: List<PointTracker.Gray>, val preview: Bitmap, val w: Int, val h: Int)

private fun loadClip(ctx: android.content.Context, uri: Uri, count: Int, fps: Int, onProgress: (Float) -> Unit): VideoClip {
    val r = MediaMetadataRetriever()
    try {
        r.setDataSource(ctx, uri)
        val durMs = r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
        val frames = ArrayList<PointTracker.Gray>()
        var preview: Bitmap? = null
        var vw = 0; var vh = 0
        val n = count.coerceAtLeast(1)
        for (i in 0 until n) {
            val us = (i * 1_000_000L / fps).coerceAtMost((durMs - 1).coerceAtLeast(0) * 1000)
            val b = r.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST) ?: break
            if (preview == null) preview = b.copy(Bitmap.Config.ARGB_8888, false)
            // نصغّر للتتبع (أسرع وكافي): أعرض جهة 320
            val k = minOf(1f, 320f / maxOf(b.width, b.height))
            val s = if (k < 1f) Bitmap.createScaledBitmap(b, (b.width * k).toInt().coerceAtLeast(8), (b.height * k).toInt().coerceAtLeast(8), true) else b
            vw = s.width; vh = s.height
            val px = IntArray(vw * vh); s.getPixels(px, 0, vw, 0, 0, vw, vh)
            frames += PointTracker.Gray.fromArgb(vw, vh, px)
            if (s !== b) s.recycle()
            b.recycle()
            onProgress((i + 1f) / n)
            if (durMs > 0 && us >= durMs * 1000 - 1000) break
        }
        if (preview == null || frames.isEmpty()) throw IllegalArgumentException("ما كدرت أقرا الفيديو")
        return VideoClip(frames, preview, vw, vh)
    } finally { r.release() }
}

/** يختار فيديو مرجعي، تلمس النقطة، ويطلع مسار حركتها كخطاف أو كحركة للعظمة المختارة. */
@Composable
fun rememberVideoTracker(st: WorkState): () -> Unit {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var clip by remember { mutableStateOf<VideoClip?>(null) }
    var loading by remember { mutableStateOf<Float?>(null) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) scope.launch {
            loading = 0f
            val s = st.project.summary
            val r = withContext(Dispatchers.IO) { runCatching { loadClip(ctx, uri, s.frames, s.fps) { p -> loading = p } } }
            loading = null
            r.onSuccess { clip = it }.onFailure { st.message = it.message ?: "ما كدرت أقرا الفيديو" }
        }
    }
    loading?.let { p ->
        Dialog({}) { Surface(shape = RoundedCornerShape(16.dp)) { Column(Modifier.padding(20.dp)) {
            Text("دا أقرا إطارات الفيديو…", fontSize = 14.sp); Spacer(Modifier.height(8.dp)); LinearProgressIndicator(progress = { p }, Modifier.fillMaxWidth())
        } } }
    }
    clip?.let { c -> TrackDialog(st, c) { clip = null } }
    return { runCatching { pick.launch("video/*") }.onFailure { st.message = "ماكو تطبيق يختار فيديو" } }
}

@Composable
private fun TrackDialog(st: WorkState, c: VideoClip, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    var pt by remember { mutableStateOf<Offset?>(null) }     // بإحداثيات إطارات التتبع
    var path by remember { mutableStateOf<List<PointTracker.Point>>(emptyList()) }
    var busy by remember { mutableStateOf<Float?>(null) }
    val img = remember(c) { c.preview.asImageBitmap() }
    val bone = st.selBone
    Dialog(onClose) {
        Surface(shape = RoundedCornerShape(18.dp), color = Color.White) {
            Column(Modifier.padding(14.dp)) {
                Text("تتبّع نقطة بالفيديو", fontWeight = FontWeight.Bold, fontSize = 16.sp, color = Brand.DeepPurple)
                Text(if (path.isEmpty()) "المس النقطة الي تريد تتبعها (مثل اليد أو الكرة) — ${c.frames.size} إطار" else "المسار طلع. طبّقه:", fontSize = 12.sp, color = Brand.Muted)
                Spacer(Modifier.height(8.dp))
                val aspect = c.w.toFloat() / c.h
                Canvas(Modifier.fillMaxWidth().aspectRatio(aspect).pointerInput(c) {
                    detectTapGestures { p -> if (busy == null) { pt = Offset(p.x / size.width * c.w, p.y / size.height * c.h); path = emptyList() } }
                }) {
                    drawImage(img, dstSize = IntSize(size.width.toInt(), size.height.toInt()))
                    val sx = size.width / c.w; val sy = size.height / c.h
                    for (i in 1 until path.size) drawLine(Color(0xFFFFC93C), Offset(path[i - 1].x * sx, path[i - 1].y * sy), Offset(path[i].x * sx, path[i].y * sy), 4f)
                    pt?.let { drawCircle(Color(0xFFF43D4E), 10f, Offset(it.x * sx, it.y * sy), style = androidx.compose.ui.graphics.drawscope.Stroke(4f)) }
                    path.lastOrNull()?.let { drawCircle(Color(0xFFFFC93C), 8f, Offset(it.x * sx, it.y * sy)) }
                }
                busy?.let { Spacer(Modifier.height(6.dp)); LinearProgressIndicator(progress = { it }, Modifier.fillMaxWidth()) }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Button({
                        val p = pt ?: return@Button
                        busy = 0f
                        scope.launch {
                            path = withContext(Dispatchers.Default) { PointTracker().track(c.frames, p.x, p.y) { busy = it } }
                            busy = null
                            val lost = path.count { it.score < 0.35f }
                            st.message = if (lost > 0) "انتتبعت ${path.size} إطار (ضاعت النقطة بـ$lost إطار وبقت بآخر مكان)" else "انتتبعت ${path.size} إطار"
                        }
                    }, enabled = pt != null && busy == null) { Text("تتبّع") }
                    if (path.isNotEmpty()) {
                        OutlinedButton({ applyToHook(st, c, path); onClose() }) { Text("خطاف جديد") }
                        if (bone != null) OutlinedButton({ applyToBone(st, c, path, bone); onClose() }) { Text("العظمة المختارة") }
                    }
                }
                TextButton(onClose) { Text("إلغاء") }
            }
        }
    }
}

/** الفيديو يتمدد على اللوحة (بنص المشهد) ونفس النسبة. */
private fun mapper(st: WorkState, c: VideoClip): (Float, Float) -> Pair<Float, Float> {
    val s = st.project.summary
    val k = minOf(s.width.toFloat() / c.w, s.height.toFloat() / c.h)
    val ox = (s.width - c.w * k) / 2f; val oy = (s.height - c.h * k) / 2f
    return { x, y -> ox + x * k to oy + y * k }
}

private fun applyToHook(st: WorkState, c: VideoClip, path: List<PointTracker.Point>) = st.run {
    if (st.layer == null) throw com.risha.studio.engine.EngineError("اختار طبقة أولاً")
    val m = mapper(st, c)
    st.project.begin()
    try {
        val (x0, y0) = m(path[0].x, path[0].y)
        val id = (st.project.call("hook_add", JSONObject().put("layer", st.layerId).put("frame", 0).put("x", x0).put("y", y0).put("name", "تتبّع فيديو")) as JSONObject).getLong("id")
        for (i in 1 until path.size) { val (x, y) = m(path[i].x, path[i].y)
            st.project.call("hook_set", JSONObject().put("layer", st.layerId).put("hook", id).put("frame", i).put("x", x).put("y", y)) }
    } finally { st.project.commit() }
    st.message = "انعمل خطاف «تتبّع فيديو» بـ${path.size} مفتاح. اربط بيه أي طبقة من لوحة الطبقات."
}

private fun applyToBone(st: WorkState, c: VideoClip, path: List<PointTracker.Point>, bone: Long) = st.run {
    val b = st.project.bones(0f)
    val n = if (b.isEmpty()) 0 else b[0].toInt()
    val o = (0 until n).map { 1 + it * 8 }.firstOrNull { b[it].toLong() == bone } ?: throw com.risha.studio.engine.EngineError("العظمة مو موجودة")
    val hx = b[o + 1]; val hy = b[o + 2]
    val s = st.project.summary
    val k = minOf(s.width.toFloat() / c.w, s.height.toFloat() / c.h)
    st.project.begin()
    try {
        for (i in path.indices) {
            val x = hx + (path[i].x - path[0].x) * k; val y = hy + (path[i].y - path[0].y) * k
            st.project.call("pose", JSONObject().put("frame", i.toFloat()).put("bone", bone).put("x", x).put("y", y).put("mode", "move").put("setup", false))
        }
    } finally { st.project.commit() }
    st.message = "العظمة صارت تمشي على مسار الفيديو (${path.size} مفتاح)"
}
