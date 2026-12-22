package com.risha.studio.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.risha.studio.R
import com.risha.studio.bubble.Bubble
import kotlinx.coroutines.delay

/**
 * لوحة ريشة الصغيرة: حرف R (شخصية ريشة) يرمش وحده داخل التطبيق — مفتوح ← نص ← مغمض ← نص ← مفتوح،
 * وأحياناً رمشتين. دائماً ظاهرة (ما بيها إظهار وإخفاء)، ونفس جدول رمشة الفقاعة.
 */
@Composable
fun BlinkingR(size: Dp = 34.dp, panel: Boolean = true, dark: Boolean = false) {
    var frame by remember { mutableIntStateOf(R.drawable.r_open) }
    LaunchedEffect(Unit) {
        while (true) for ((f, ms) in Bubble.blinkPlan()) { frame = f; delay(ms) }
    }
    // نحمّل الإطارات الثلاثة مرة وحدة حتى الرمشة ما تتأخر
    val open = painterResource(R.drawable.r_open); val half = painterResource(R.drawable.r_half); val closed = painterResource(R.drawable.r_closed)
    val p = when (frame) { R.drawable.r_half -> half; R.drawable.r_closed -> closed; else -> open }
    val img = @Composable { Image(p, "ريشة", Modifier.size(size, size * 229f / 256f)) }
    if (!panel) { img(); return }
    Box(Modifier.clip(RoundedCornerShape(12.dp)).background(if (dark) Color(0x33FFFFFF) else Color.White)
        .border(1.dp, if (dark) Color(0x22FFFFFF) else Color(0x14000000), RoundedCornerShape(12.dp)).padding(horizontal = 6.dp, vertical = 3.dp),
        contentAlignment = Alignment.Center) { img() }
}
