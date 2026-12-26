package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

/** مساعد المسافات (مخطط التوقيت مثل الي يرسمه الرسام على حافة الورقة): تختار عدد الرسمات والتسهيل وتشوف وين تنحط كل وحدة. */
@Composable
fun SpacingDialog(st: WorkState, onDismiss: () -> Unit) {
    val range = remember { runCatching { st.inbetweenRange() } }
    var step by remember { mutableIntStateOf(1) }
    var ease by remember { mutableIntStateOf(0) }
    val eases = listOf(
        "متساوي" to JSONObject().put("kind", "linear"),
        "بطيء بالبداية" to JSONObject().put("kind", "ease_in"),
        "بطيء بالنهاية" to JSONObject().put("kind", "ease_out"),
        "بطيء بالطرفين" to JSONObject().put("kind", "ease"),
        "يلصق بالبداية بقوة" to JSONObject().put("kind", "pow").put("c", 2.5),
        "يلصق بالنهاية بقوة" to JSONObject().put("kind", "pow").put("c", 0.4),
    )
    AlertDialog(onDismissRequest = onDismiss, title = { Text("مساعد المسافات") },
        text = {
            val r = range.getOrNull()
            if (r == null) { Text(range.exceptionOrNull()?.message ?: "وكّف بين رسمتين", fontSize = 14.sp); return@AlertDialog }
            val (a, b) = r
            val pts = st.spacingChart(a, b, step, eases[ease].second)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("بين الإطار ${a + 1} والإطار ${b + 1}: ${pts.size} رسمة وسيطة", fontSize = 13.sp)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(1 to "كل إطار", 2 to "كل إطارين", 3 to "كل 3").forEach { (k, n) -> FilterChip(step == k, { step = k }, { Text(n, fontSize = 12.sp) }) }
                }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    eases.forEachIndexed { i, e -> FilterChip(ease == i, { ease = i }, { Text(e.first, fontSize = 12.sp) }) }
                }
                // المخطط: خط، والرسمتين الأساسيات بالطرفين (طويلات)، والوسيطة شحطات قصيرة بمكانها
                val ink = MaterialTheme.colorScheme.onSurface
                Canvas(Modifier.fillMaxWidth().height(70.dp)) {
                    val y = size.height / 2; val x0 = 16f; val x1 = size.width - 16f
                    drawLine(ink, Offset(x0, y), Offset(x1, y), 3f)
                    listOf(x0, x1).forEach { drawLine(Color(0xFFE0453A), Offset(it, y - 28f), Offset(it, y + 28f), 6f) }
                    pts.forEach { (_, t) -> val x = x0 + (x1 - x0) * t; drawLine(ink, Offset(x, y - 16f), Offset(x, y + 16f), 3f) }
                }
                Text("الشحطات المتقاربة = حركة بطيئة، المتباعدة = سريعة.", fontSize = 12.sp, color = com.risha.studio.ui.Brand.Muted)
            }
        },
        confirmButton = { TextButton({ onDismiss(); st.inbetween(step, eases[ease].second) }, enabled = range.isSuccess) { Text("ارسم الوسيطة") } },
        dismissButton = { TextButton(onDismiss) { Text("إلغاء") } })
}
