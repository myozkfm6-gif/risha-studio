package com.risha.studio.splash

import androidx.compose.animation.core.*
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.R
import com.risha.studio.ui.Brand

/** شاشة البداية: صورة الديك من الهوية + شريط تحميل حقيقي يتبع تحميل المحرك. */
@Composable
fun SplashScreen(progress: Float, error: String?) {
    val p by animateFloatAsState(progress, tween(400), label = "p")
    val shimmer = rememberInfiniteTransition(label = "s").animateFloat(0f, 1f, infiniteRepeatable(tween(1400), RepeatMode.Restart), label = "x")
    Box(Modifier.fillMaxSize().background(Color(0xFFEFE8FC))) {
        // الصورة بعرض الشاشة حتى ما ينقص الشعار، وحافتها تذوب بالخلفية وين ينزل الشريط
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val wide = maxWidth > maxHeight
            Image(painterResource(R.drawable.splash_art), null, if (wide) Modifier.fillMaxSize() else Modifier.fillMaxWidth(), contentScale = if (wide) ContentScale.Fit else ContentScale.FillWidth, alignment = Alignment.TopCenter)
            if (!wide) {
                val end = maxWidth * (1880f / 1152f)
                Box(Modifier.fillMaxWidth().offset(y = end - 90.dp).height(91.dp).background(androidx.compose.ui.graphics.Brush.verticalGradient(listOf(Color(0x00EFE8FC), Color(0xFFEFE8FC)))))
            }
        }
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 48.dp, vertical = 56.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(50)).background(Color(0x337D1FF1))) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(p.coerceIn(0.04f, 1f)).clip(RoundedCornerShape(50)).background(Brand.buttonGradient))
                Box(Modifier.fillMaxHeight().width(36.dp).offset(x = (shimmer.value * 260).dp).background(Color(0x33FFFFFF)))
            }
            Spacer(Modifier.height(10.dp))
            Text(error ?: "جارٍ تجهيز المحرك…", color = if (error != null) Brand.RoosterRed else Color(0xFF2A1458),
                fontWeight = FontWeight.SemiBold, fontSize = 14.sp, textAlign = TextAlign.Center)
        }
    }
}
