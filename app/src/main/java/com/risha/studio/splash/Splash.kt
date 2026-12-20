package com.risha.studio.splash

import androidx.compose.animation.core.*
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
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
    Box(Modifier.fillMaxSize().background(Color(0xFFFAE9D7))) {
        Image(painterResource(R.drawable.splash_art), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, alignment = Alignment.TopCenter)
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 48.dp, vertical = 56.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(50)).background(Color(0x33FF8A1E))) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(p.coerceIn(0.04f, 1f)).clip(RoundedCornerShape(50)).background(Brand.buttonGradient))
                Box(Modifier.fillMaxHeight().width(36.dp).offset(x = (shimmer.value * 260).dp).background(Color(0x33FFFFFF)))
            }
            Spacer(Modifier.height(10.dp))
            Text(error ?: "جارٍ تجهيز المحرك…", color = if (error != null) Brand.RoosterRed else Brand.DeepPurple,
                fontWeight = FontWeight.SemiBold, fontSize = 14.sp, textAlign = TextAlign.Center)
        }
    }
}
