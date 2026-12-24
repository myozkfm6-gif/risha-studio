package com.risha.studio.workspace

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Dialog
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.engine.Renderer
import kotlinx.coroutines.android.awaitFrame
import kotlinx.coroutines.yield

/**
 * العارض السريع (Flipbook): يرسم كل الإطارات مرة وحدة بالذاكرة بحجم الشاشة، وبعدها يشغلها بدون أي حساب —
 * فالتشغيل يمشي بالسرعة الحقيقية حتى لو المشهد ثقيل. التوقيت بالساعة مو بعدّ الإطارات، فما يتأخر.
 */
@Composable
fun QuickViewer(st: WorkState, onClose: () -> Unit) {
    val s = st.project.summary
    val frames = remember { mutableStateListOf<Bitmap>() }
    var ready by remember { mutableStateOf(false) }
    var playing by remember { mutableStateOf(true) }
    var speed by remember { mutableFloatStateOf(1f) }
    var pingPong by remember { mutableStateOf(false) }
    var idx by remember { mutableIntStateOf(0) }
    var budgetNote by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        // ميزانية الذاكرة: ربع ذاكرة التطبيق للإطارات كحد أعلى
        val budget = Runtime.getRuntime().maxMemory() / 4
        val maxSide = 960f
        var scale = minOf(1f, maxSide / maxOf(s.width, s.height))
        val per = { k: Float -> (s.width * k).toLong() * (s.height * k).toLong() * 4L }
        while (per(scale) * s.frames > budget && scale > 0.15f) scale *= 0.85f
        if (scale < minOf(1f, maxSide / maxOf(s.width, s.height)) * 0.99f) budgetNote = "صغّرت الصورة حتى تلم الإطارات بالذاكرة"
        val r = Renderer()
        for (i in 0 until s.frames) {
            frames += r.renderFrame(st.project, i.toFloat(), scale)
            if (i % 2 == 1) yield()   // المحرك على نفس الخيط؛ نخلي الواجهة تتنفس
        }
        ready = true
    }
    DisposableEffect(Unit) { onDispose { frames.forEach { it.recycle() }; frames.clear() } }

    // التشغيل بالساعة: كل إطار شاشة نحسب أي إطار لازم يبين
    LaunchedEffect(ready, playing, speed, pingPong) {
        if (!ready || !playing || frames.isEmpty()) return@LaunchedEffect
        val n = frames.size
        val start = awaitFrame(); val startIdx = idx
        while (true) {
            val t = (awaitFrame() - start) / 1e9 * s.fps * speed
            val k = startIdx + t.toLong()
            idx = if (!pingPong || n < 2) (k % n).toInt() else { val p = (k % (2 * n - 2)).toInt(); if (p < n) p else 2 * n - 2 - p }
        }
    }

    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false)) {
        Column(Modifier.fillMaxSize().background(Color(0xFF14111A)).padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                if (!ready) Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("دا أجهّز الإطارات… ${frames.size} / ${s.frames}", color = Color.White, fontSize = 14.sp)
                    Spacer(Modifier.height(8.dp))
                    LinearProgressIndicator(progress = { frames.size / s.frames.coerceAtLeast(1).toFloat() }, Modifier.width(220.dp))
                } else frames.getOrNull(idx)?.let { b ->
                    Image(b.asImageBitmap(), null, Modifier.fillMaxSize())
                }
            }
            budgetNote?.let { Text(it, color = Color(0xFFBBB3C7), fontSize = 11.sp) }
            if (ready) {
                Slider(idx.toFloat(), { playing = false; idx = it.toInt().coerceIn(0, frames.size - 1) }, valueRange = 0f..(frames.size - 1).coerceAtLeast(1).toFloat())
                Text("${idx + 1} / ${frames.size}", color = Color.White, fontSize = 12.sp)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Button({ playing = !playing }, enabled = ready) { Text(if (playing) "وقّف" else "شغّل") }
                listOf(0.25f to "¼", 0.5f to "½", 1f to "×1", 2f to "×2").forEach { (v, l) -> FilterChip(speed == v, { speed = v }, { Text(l) }) }
                FilterChip(pingPong, { pingPong = !pingPong }, { Text("ذهاب وإياب") })
                TextButton(onClose) { Text("سكّر", color = Color.White) }
            }
        }
    }
}
