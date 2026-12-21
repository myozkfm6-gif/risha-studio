package com.risha.studio.workspace

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.*
import kotlin.math.PI
import kotlin.math.sin

/** مكتبة الفرش: عائلات، ومعاينة حقيقية لكل فرشاة بنفس محرك الفرش. */
@Composable
fun BrushLibrary(st: WorkState, onClose: () -> Unit) {
    var fam by remember { mutableStateOf(st.brushPreset?.family ?: Brushes.families.first()) }
    RigPanelBox("مكتبة الفرش (${Brushes.all.size} فرشاة)", onClose) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Brushes.families.forEach { f -> FilterChip(fam == f, { fam = f }, { Text("$f (${Brushes.all.count { it.family == f }})", fontSize = 11.sp) }) }
        }
        val list = remember(fam) { Brushes.all.filter { it.family == fam } }
        LazyColumn(Modifier.heightIn(max = 400.dp)) {
            items(list, key = { it.id }) { b ->
                val sel = st.brushPreset?.id == b.id
                Row(Modifier.fillMaxWidth().padding(vertical = 2.dp).clip(RoundedCornerShape(12.dp))
                    .background(if (sel) Brand.SoftPeach else Color.Transparent).border(1.dp, if (sel) Brand.SunnyOrange else Brand.Line, RoundedCornerShape(12.dp))
                    .clickable { st.usePreset(b); onClose() }.padding(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    BrushPreview(b, st.color, Modifier.width(120.dp).height(34.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(b.name, fontSize = 12.sp, fontWeight = if (sel) FontWeight.Bold else FontWeight.Normal, color = Brand.DeepPurple)
                }
            }
        }
    }
}

/** معاينة بنفس خوارزمية الفرشاة على منحنى موجي. */
@Composable
fun BrushPreview(b: BrushPreset, color: Int, modifier: Modifier) {
    val strokes = remember(b.id, color) {
        val pts = (0..40).map { i -> val t = i / 40f; listOf(8f + t * 224f, 34f + sin(t * 2 * PI).toFloat() * 16f, 0.35f + 0.65f * sin(t * PI).toFloat()) }
        Brushes.strokes(b, pts, color, 0.55f.coerceAtMost(20f / b.size.coerceAtLeast(1f)).coerceAtLeast(0.25f), 1f, 7)
    }
    Canvas(modifier) {
        val k = size.width / 240f
        for (s in strokes) {
            val p = s.getJSONArray("points")
            val col = Color(s.getLong("color").toInt()).copy(alpha = s.getDouble("opacity").toFloat().coerceIn(0f, 1f))
            if (!s.isNull("fill")) {
                val path = Path()
                for (i in 0 until p.length()) { val o = p.getJSONObject(i); val x = o.getDouble("x").toFloat() * k; val y = o.getDouble("y").toFloat() * k * 0.5f + 2f
                    if (i == 0) path.moveTo(x, y) else path.lineTo(x, y) }
                path.close(); drawPath(path, col)
            } else {
                val w = s.getDouble("width").toFloat() * k
                for (i in 1 until p.length()) {
                    val a = p.getJSONObject(i - 1); val c = p.getJSONObject(i)
                    drawLine(col, Offset(a.getDouble("x").toFloat() * k, a.getDouble("y").toFloat() * k * 0.5f + 2f), Offset(c.getDouble("x").toFloat() * k, c.getDouble("y").toFloat() * k * 0.5f + 2f),
                        (w * c.getDouble("p").toFloat()).coerceAtLeast(0.6f), cap = androidx.compose.ui.graphics.StrokeCap.Round)
                }
            }
        }
    }
}
