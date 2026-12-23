package com.risha.studio.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Ic
import com.risha.studio.ui.Icon
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

private class PieItem(val ic: Ic, val label: String, val active: Boolean, val run: () -> Unit)

/** القائمة الدائرية (Pie menu): زر صغير بزاوية اللوحة يفتح دائرة بأكثر الأدوات استعمالاً حول نص اللوحة. */
@Composable
fun BoxScope.PieMenu(st: WorkState) {
    var open by remember { mutableStateOf(false) }
    val items = listOf(
        PieItem(Ic.Brush, "فرشاة", st.tool == Tool.Brush && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Brush },
        PieItem(Ic.Eraser, "ممحاة", st.tool == Tool.Eraser && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Eraser },
        PieItem(Ic.Bucket, "تعبئة", st.tool == Tool.Bucket && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Bucket },
        PieItem(Ic.Lasso, "تحديد", st.tool == Tool.Select && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Select },
        PieItem(Ic.Eyedropper, "قطّارة", st.tool == Tool.Picker && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Picker },
        PieItem(Ic.Pen, "قلم منحنيات", st.tool == Tool.Pen && st.mode == Mode.Draw) { st.mode = Mode.Draw; st.tool = Tool.Pen },
        PieItem(Ic.Undo, "تراجع", false) { st.run { st.project.undo() }; st.refreshBox() },
        PieItem(Ic.Redo, "إعادة", false) { st.run { st.project.redo() }; st.refreshBox() },
        PieItem(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل", st.playing) { st.playing = !st.playing },
        PieItem(Ic.Search, "أمر…", false) { st.searchOpen = true },
    )
    if (open) {
        // الخلفية: لمسة برّا الدائرة تسكّرها
        Box(Modifier.matchParentSize().background(Color(0x55000000)).clickable(remember { MutableInteractionSource() }, null) { open = false })
        val r = with(LocalDensity.current) { 110.dp.toPx() }
        items.forEachIndexed { i, it ->
            val a = -Math.PI / 2 + 2 * Math.PI * i / items.size
            Column(Modifier.align(Alignment.Center).offset { IntOffset((r * cos(a)).roundToInt(), (r * sin(a)).roundToInt()) }
                .size(64.dp).shadow(6.dp, CircleShape).clip(CircleShape).background(if (it.active) Brand.DeepPurple else Brand.Surface)
                .clickable { open = false; it.run() }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon(it.ic, if (it.active) Color.White else Brand.DeepPurple, 22.dp)
                Text(it.label, fontSize = 9.sp, color = if (it.active) Color.White else Brand.DeepPurple, maxLines = 1)
            }
        }
        Box(Modifier.align(Alignment.Center).size(46.dp).clip(CircleShape).background(Brand.RoosterRed).clickable { open = false }, contentAlignment = Alignment.Center) {
            Icon(Ic.Close, Color.White, 20.dp)
        }
    }
    Box(Modifier.align(Alignment.BottomEnd).padding(12.dp).size(46.dp).shadow(6.dp, CircleShape).clip(CircleShape).background(Brand.Surface).clickable { open = !open },
        contentAlignment = Alignment.Center) { Icon(Ic.Joystick, Brand.DeepPurple, 24.dp) }
}

/** تقليب الرسمات (Flipping/Rolling مثل الورق): اسحب يمين ويسار وتشوف الرسمات بسرعة، وتفلت يرجع لإطارك. */
@Composable
fun FlipStrip(st: WorkState) {
    val stepPx = with(LocalDensity.current) { 22.dp.toPx() }
    var origin by remember { mutableIntStateOf(-1) }
    var acc by remember { mutableFloatStateOf(0f) }
    Box(Modifier.height(30.dp).widthIn(min = 92.dp).clip(RoundedCornerShape(15.dp)).background(if (origin >= 0) Brand.DeepPurple else Color(0x1A5B124F))
        .pointerInput(st.layerId) {
            detectHorizontalDragGestures(
                onDragStart = { st.playing = false; origin = st.frame; acc = 0f },
                onDragEnd = { if (origin >= 0) st.frame = origin; origin = -1 },
                onDragCancel = { if (origin >= 0) st.frame = origin; origin = -1 },
            ) { ch, dx ->
                ch.consume(); acc += dx
                val starts = st.layer?.cells?.map { it.frame }?.sorted()?.takeIf { it.size >= 2 } ?: (0 until st.project.summary.frames).toList()
                val oi = starts.indexOfLast { it <= origin }.coerceAtLeast(0)
                val i = (oi + (acc / stepPx).toInt()).coerceIn(0, starts.size - 1)
                st.frame = starts[i]
            }
        }.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
        Text(if (origin >= 0) "${st.frame + 1}" else "⟷ قلّب", fontSize = 12.sp, color = if (origin >= 0) Color.White else Brand.DeepPurple)
    }
}
