package com.risha.studio.onboarding

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import com.risha.studio.ui.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.R
import com.risha.studio.ui.Brand
import com.risha.studio.ui.FeatureCard
import com.risha.studio.ui.GradientButton
import com.risha.studio.ui.Ic
import com.risha.studio.ui.PageDots
import com.risha.studio.ui.Pill
import com.risha.studio.ui.Poppins

data class Feature(val icon: Ic, val title: String, val sub: String, val colors: List<Color>)
data class Step(val art: Int, val pill: String, val pillIcon: Ic, val line1: String, val line2: String, val latinLogo: Boolean, val body: String, val features: List<Feature>)

private val warm = listOf(Color(0xFFFF9A2E), Color(0xFFF43D4E))
private val cool = listOf(Color(0xFF7B3FE4), Color(0xFF2EA8E6))
private val pink = listOf(Color(0xFFFF5F8F), Color(0xFFFF8A1E))

/** نصوص الشاشات الخمس كما في تصميم الهوية. */
val steps = listOf(
    Step(R.drawable.onboard_1, "تطبيق محرك الرسم", Ic.Brush, "أهلاً بك في", "ريشة", true,
        "ارسم، أبدع، وألهم العالم بألوانك! منصة ريشة تمنحك أدوات رسم ذكية وممتعة لتحويل أفكارك إلى لوحات ملونة بسهولة وإبداع.",
        listOf(Feature(Ic.Brush, "أدوات رسم ذكية", "فرش وألوان بلا حدود", warm), Feature(Ic.Spark, "أطلق إبداعك", "لوحاتك، أسلوبك الخاص", cool), Feature(Ic.Heart, "شارك وألهم", "ألهم الآخرين بفنّك", pink))),
    Step(R.drawable.onboard_2, "خطوة 2 من 5", Ic.Brush, "أدوات رسم", "احترافية", false,
        "فرش متنوعة، ألوان غنية، وطبقات ذكية تمنحك حرية كاملة للتحكم في تفاصيل لوحاتك باحترافية وسهولة.",
        listOf(Feature(Ic.Brush, "فرش متنوعة", "أشكال وأحجام لكل لمسة", pink), Feature(Ic.Palette, "ألوان غنية", "لوحة ألوان بلا حدود", warm), Feature(Ic.Layers, "طبقات ذكية", "نظّم عملك بمرونة", cool))),
    Step(R.drawable.onboard_3, "تقنية التحريك", Ic.Rig, "ربط العظام", "الذكي", false,
        "شبكة العظام والمفاصل تمنح شخصيتك حركة سلسة وطبيعية في كل رسمة، لتتحرك وتقفز وترقص كما تتخيل!",
        listOf(Feature(Ic.Undo, "تحريك طبيعي", "قفز، مشي، رقص وأكثر", cool), Feature(Ic.Bone, "مفاصل ذكية", "حركة دقيقة في كل اتجاه", pink), Feature(Ic.Rig, "شبكة عظام متكاملة", "هيكل مرن لكل حركة", warm))),
    Step(R.drawable.onboard_4, "خطوة 4 من 5", Ic.Film, "حرّك", "بعظام حقيقية", false,
        "حرّك شخصياتك ورسومك بسهولة! استخدم الخط الزمني Timeline والإطارات لتصنع حركات سلسة وممتعة كالمحترفين.",
        listOf(Feature(Ic.Frames, "الخط الزمني", "تحكّم بالحركة بسهولة", warm), Feature(Ic.Layers, "الإطارات", "حركة سلسة إطاراً بإطار", cool), Feature(Ic.Play, "معاينة فورية", "شاهد نتيجتك مباشرة", pink))),
    Step(R.drawable.onboard_5, "الخطوة الأخيرة", Ic.Brush, "ابدأ رحلتك", "الإبداعية", false,
        "عالمك مليء بالألوان والإبداع!\nارسم، صمّم، وشارك أعمالك الجميلة الآن.", emptyList()),
)

@Composable
fun OnboardingScreen(onDone: () -> Unit) {
    var page by remember { mutableIntStateOf(0) }
    val next: () -> Unit = { if (page < steps.lastIndex) page++ else onDone() }
    Box(
        Modifier.fillMaxSize().background(Brand.bgGradient)
            .pointerInput(Unit) {
                var acc = 0f
                detectHorizontalDragGestures(onDragEnd = {
                    // RTL: السحب لليسار = التالي
                    if (acc < -80 && page < steps.lastIndex) page++ else if (acc > 80 && page > 0) page--
                    acc = 0f
                }) { _, d -> acc += d }
            },
    ) {
        AnimatedContent(page, transitionSpec = {
            val dir = if (targetState > initialState) -1 else 1
            (slideInHorizontally(tween(380)) { it * dir / 3 } + fadeIn(tween(380))) togetherWith (slideOutHorizontally(tween(300)) { -it * dir / 3 } + fadeOut(tween(250)))
        }, label = "onboard") { p -> StepPage(steps[p], p, steps.size, onNext = next, onSkip = onDone) }
        if (page == 0) Box(Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 4.dp).clip(RoundedCornerShape(16.dp)).background(Brand.Surface.copy(alpha = 0.82f)).padding(horizontal = 4.dp)) { com.risha.studio.ui.LangChooser(compact = true) }
    }
}

@Composable
private fun Title(step: Step, big: Int) {
    Text(step.line1, color = Brand.DeepPurple, fontWeight = FontWeight.Black, fontSize = big.sp, lineHeight = (big * 1.15f).sp)
    if (step.latinLogo) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Roosha", style = TextStyle(brush = Brand.logoGradient, fontFamily = Poppins, fontWeight = FontWeight.Bold, fontSize = (big * 1.15f).sp))
            Spacer(Modifier.width(8.dp))
            if (!com.risha.studio.ui.Lang.english) Text(step.line2, style = TextStyle(brush = Brand.titleGradient, fontWeight = FontWeight.Black, fontSize = (big * 1.1f).sp))
        }
    } else {
        Text(step.line2, style = TextStyle(brush = Brand.titleGradient, fontWeight = FontWeight.Black, fontSize = (big * 1.2f).sp, lineHeight = (big * 1.35f).sp))
    }
    // خط الفرشاة تحت العنوان
    Box(Modifier.padding(top = 2.dp).width((big * 7).dp).height(5.dp).clip(RoundedCornerShape(50)).background(Brand.titleGradient))
}

@Composable
private fun StepPage(step: Step, index: Int, count: Int, onNext: () -> Unit, onSkip: () -> Unit) {
    val last = index == count - 1
    val appear by animateFloatAsState(1f, tween(500), label = "a")
    BoxWithConstraints(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
        val wide = maxWidth > maxHeight
        val content: @Composable (Modifier) -> Unit = { m ->
            Column(m, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Pill(step.pill, step.pillIcon)
                Title(step, if (wide) 34 else 32)
                Text(step.body, color = Brand.DeepPurple.copy(alpha = 0.9f), fontSize = 16.sp, lineHeight = 23.sp)
                if (step.features.isNotEmpty()) {
                    Row(Modifier.height(androidx.compose.foundation.layout.IntrinsicSize.Min).padding(bottom = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        step.features.forEach { FeatureCard(it.icon, it.title, it.sub, it.colors, Modifier.weight(1f).fillMaxHeight()) }
                    }
                }
            }
        }
        val bottom: @Composable () -> Unit = {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                GradientButton(if (last) "ابدأ الآن" else "التالي", if (last) "Start Now" else "Next", onClick = onNext)
                Spacer(Modifier.weight(1f))
                PageDots(count, index)
            }
        }
        if (wide) {
            Row(Modifier.fillMaxSize().padding(20.dp)) {
                Image(painterResource(step.art), null, Modifier.fillMaxHeight().aspectRatio(808f / 899f).clip(RoundedCornerShape(28.dp)), contentScale = ContentScale.Crop)
                Spacer(Modifier.width(24.dp))
                Column(Modifier.weight(1f).fillMaxHeight()) {
                    content(Modifier.weight(1f).verticalScroll(rememberScrollState()))
                    bottom()
                }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Box {
                    Image(painterResource(step.art), null, Modifier.fillMaxWidth().aspectRatio(808f / 720f), contentScale = ContentScale.Crop, alignment = Alignment.TopCenter, alpha = appear)
                    Row(Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("${index + 1} / $count", color = Brand.DeepPurple, fontFamily = Poppins, fontSize = 13.sp,
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(Brand.Surface.copy(alpha = 0.82f)).padding(horizontal = 10.dp, vertical = 3.dp))
                        Spacer(Modifier.weight(1f))
                        if (!last) Text("تخطّي", color = Brand.VividPurple, fontWeight = FontWeight.Bold,
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(Brand.Surface.copy(alpha = 0.82f)).clickable(onClick = onSkip).padding(horizontal = 14.dp, vertical = 4.dp))
                    }
                }
                content(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 6.dp))
                Box(Modifier.padding(horizontal = 20.dp, vertical = 14.dp)) { bottom() }
            }
        }
    }
}
