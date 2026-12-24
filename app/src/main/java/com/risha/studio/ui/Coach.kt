package com.risha.studio.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.unit.dp

/** الدرس يأشر على الزر المطلوب بإطار يرمش (رسمتين بالثانية بس، مو حركة مستمرة). بدون درس: مقارنة وحدة وبس. */
object Coach { var target by mutableStateOf<String?>(null) }

fun Modifier.coach(label: String): Modifier = if (Coach.target != label) this else composed {
    var on by remember { mutableStateOf(true) }
    LaunchedEffect(Unit) { while (true) { kotlinx.coroutines.delay(500); on = !on } }
    border(2.5.dp, Brand.SunnyOrange.copy(alpha = if (on) 1f else 0.35f), RoundedCornerShape(6.dp))
}
