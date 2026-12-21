package com.risha.studio.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties

/**
 * نظام أزرار الأدوات الموحد (بأسلوب برامج التحريك الاحترافية مثل Moho):
 * أبعاد ثابتة، أيقونة خطية 20dp واسم صغير تحتها، زوايا مستطيلة ناعمة (3dp)، خلفيات فحمية بلا تدرج ولا ظل ولا توهج.
 * محدد = خلفية رمادية أفتح + خط برتقالي هادئ تحت الزر. ضغط = تفتيح بسيط. معطل = شفافية 38٪ بدون إخفاء.
 * ضغطة مطولة = تلميح باسم الأداة ووظيفتها.
 */
object Pro {
    val Bg = Color(0xFF1E1F22)
    val Bar = Color(0xFF26272B)
    val Bar2 = Color(0xFF2B2C30)
    val Stage = Color(0xFF17181A)
    val Hover = Color(0xFF34353A)
    val Selected = Color(0xFF3B3C42)
    val Line = Color(0xFF3A3B40)
    val Text = Color(0xFFE6E6E8)
    val Dim = Color(0xFF9A9BA1)
    val Accent = Color(0xFFE8933A) // برتقالي هادئ من هوية ريشة
    val ToolW = 54.dp
    val ToolH = 46.dp
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ProTool(
    icon: Ic, label: String, selected: Boolean = false, enabled: Boolean = true, hint: String? = null,
    width: androidx.compose.ui.unit.Dp = Pro.ToolW, onClick: () -> Unit,
) {
    val src = remember { MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    var tip by remember { mutableStateOf(false) }
    val bg = when { selected -> Pro.Selected; pressed -> Pro.Hover; else -> Color.Transparent }
    val tint = if (selected) Color.White else Pro.Text
    Box {
        Column(
            Modifier.padding(horizontal = 1.dp).width(width).height(Pro.ToolH).clip(RoundedCornerShape(3.dp)).background(bg)
                .drawBehind { if (selected) drawLine(Pro.Accent, Offset(size.width * 0.18f, size.height - 1.5.dp.toPx()), Offset(size.width * 0.82f, size.height - 1.5.dp.toPx()), 2.dp.toPx()) }
                .combinedClickable(interactionSource = src, indication = null, enabled = enabled, role = Role.Button, onLongClick = { tip = true }, onClick = onClick)
                .alpha(if (enabled) 1f else 0.38f)
                .semantics { contentDescription = label },
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
        ) {
            Icon(icon, tint, 20.dp)
            Spacer(Modifier.height(3.dp))
            Text(label, color = if (selected) Color.White else Pro.Dim, fontSize = 9.sp, lineHeight = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center, fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium, modifier = Modifier.padding(horizontal = 2.dp))
        }
        if (tip) Popup(alignment = Alignment.BottomCenter, offset = IntOffset(0, 120), onDismissRequest = { tip = false }, properties = PopupProperties(focusable = true)) {
            Column(Modifier.widthIn(max = 220.dp).clip(RoundedCornerShape(4.dp)).background(Color(0xFF111214)).padding(horizontal = 10.dp, vertical = 7.dp)) {
                Text(label, color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                if (hint != null) Text(hint, color = Pro.Dim, fontSize = 11.sp, lineHeight = 14.sp)
            }
        }
    }
}

/** فاصل رفيع بين مجموعات الأدوات. */
@Composable
fun ProSep() = Box(Modifier.padding(horizontal = 5.dp).width(1.dp).height(30.dp).background(Pro.Line))

/** مجموعة أدوات بعنوان اختياري صغير. */
@Composable
fun ProGroup(content: @Composable RowScope.() -> Unit) = Row(verticalAlignment = Alignment.CenterVertically, content = content)
