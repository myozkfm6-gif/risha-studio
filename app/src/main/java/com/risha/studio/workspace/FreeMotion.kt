package com.risha.studio.workspace

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.*

private val PARTS = listOf("head" to "الراس", "upper" to "الصدر والإيدين", "lower" to "الحوض والرجلين")
private val PART_COLORS = listOf(Color(0xFFE0457B), Color(0xFF2E8BE6), Color(0xFF2FA35A))

/** الحركة الحرة: الشخصية وحدها، وثلاث مربعات بنص كل واحد دائرة تنسحب، وتحت كل مربع عين تخفيه. */
@Composable
fun FreeMotionScreen(st: WorkState, onClose: () -> Unit) {
    androidx.activity.compose.BackHandler { onClose() }
    val s = st.project.summary
    BoxWithConstraints(Modifier.fillMaxSize().background(Color(s.background)).systemBarsPadding()) {
        val wide = maxWidth > maxHeight
        val box = if (wide) ((maxHeight - 40.dp) / 3 - 40.dp).coerceIn(64.dp, 120.dp) else ((maxWidth - 40.dp) / 3).coerceIn(80.dp, 130.dp)
        Box(Modifier.fillMaxSize().clipToBounds().onSizeChanged { if (it.width > 0) st.fit(it.width.toFloat(), it.height.toFloat()) }) { DocCanvas(st, NoInput, { st.view = it }) }
        val boxes: @Composable () -> Unit = { PARTS.indices.forEach { FreeStick(st, it, box) } }
        if (wide) Column(Modifier.align(Alignment.CenterEnd).padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp), horizontalAlignment = Alignment.CenterHorizontally) { boxes() }
        else Row(Modifier.align(Alignment.BottomCenter).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Bottom) { boxes() }
        Row(Modifier.align(Alignment.TopStart).padding(8.dp).clip(RoundedCornerShape(16.dp)).background(Brand.Surface.copy(alpha = 0.92f)), verticalAlignment = Alignment.CenterVertically) {
            ToolButton(Ic.Close, "إغلاق الحركة الحرة", onClick = onClose)
            ToolButton(Ic.Undo, "تراجع", enabled = s.canUndo) { st.run { st.project.undo() } }
            ToolButton(Ic.Redo, "إعادة", enabled = s.canRedo) { st.run { st.project.redo() } }
            ToolButton(Ic.Turn, "رجّع الوقفة الأصلية") { PARTS.indices.forEach { st.freeKnobs[it] = Offset.Zero; st.freePose(it, Offset.Zero) } }
            ToolButton(if (st.playing) Ic.Pause else Ic.Play, if (st.playing) "إيقاف" else "تشغيل") { st.playing = !st.playing }
            ScreenshotButton(st)
        }
        st.message?.let { m -> Text(m, color = Color.White, fontSize = 13.sp, modifier = Modifier.align(Alignment.TopCenter).padding(top = 70.dp).clip(RoundedCornerShape(12.dp))
            .background(Color(0xCC222222)).pointerInput(m) { detectTapGestures { st.message = null } }.padding(horizontal = 12.dp, vertical = 8.dp)) }
    }
    DisposableEffect(Unit) { onDispose { st.viewInit = false } }
}

fun WorkState.freePose(part: Int, v: Offset) = run {
    project.call("free_pose", obj("frame" to frame.toFloat(), "part" to PARTS[part].first, "x" to v.x, "y" to v.y), touch = false); live()
}

@Composable
private fun FreeStick(st: WorkState, i: Int, size: Dp) {
    val (_, name) = PARTS[i]
    val color = PART_COLORS[i]
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        if (!st.freeHidden[i]) Box(Modifier.size(size).clip(RoundedCornerShape(10.dp)).background(color.copy(alpha = 0.16f)).border(2.dp, color, RoundedCornerShape(10.dp))
            .semantics { contentDescription = tr(name) }
            .pointerInput(i) {
                var live = false
                detectDragGestures(
                    onDragStart = { live = st.run { st.project.begin() } },
                    onDragEnd = { if (live) st.run { st.project.commit() }; live = false },
                    onDragCancel = { if (live) st.run { st.project.rollback() }; live = false },
                ) { change, drag ->
                    change.consume()
                    val half = this.size.width / 2f * 0.8f
                    val old = st.freeKnobs[i]
                    val v = Offset((old.x + drag.x / half).coerceIn(-1f, 1f), (old.y + drag.y / half).coerceIn(-1f, 1f))
                    st.freeKnobs[i] = v
                    if (live) st.freePose(i, v)
                }
            }) {
            Canvas(Modifier.fillMaxSize()) {
                val c = Offset(this.size.width / 2, this.size.height / 2); val half = this.size.width / 2 * 0.8f
                drawLine(color.copy(alpha = 0.4f), Offset(c.x, 8f), Offset(c.x, this.size.height - 8f), 1.5f)
                drawLine(color.copy(alpha = 0.4f), Offset(8f, c.y), Offset(this.size.width - 8f, c.y), 1.5f)
                val k = c + Offset(st.freeKnobs[i].x * half, st.freeKnobs[i].y * half)
                drawCircle(Color.White, this.size.width * 0.13f, k); drawCircle(color, this.size.width * 0.095f, k)
            }
            Text(name, fontSize = 9.sp, color = color, modifier = Modifier.align(Alignment.TopCenter).padding(top = 2.dp))
        }
        // العين تبقى حتى لو انخفى المربع
        Box(Modifier.padding(top = 3.dp).size(30.dp).clip(CircleShape).background(Brand.Surface.copy(alpha = 0.92f)).border(1.5.dp, color, CircleShape)
            .semantics { contentDescription = tr(if (st.freeHidden[i]) "إظهار مربع $name" else "إخفاء مربع $name") }
            .pointerInput(i) { detectTapGestures { st.freeHidden[i] = !st.freeHidden[i] } }, contentAlignment = Alignment.Center) {
            Icon(if (st.freeHidden[i]) Ic.EyeOff else Ic.Eye, color, 18.dp)
        }
    }
}
