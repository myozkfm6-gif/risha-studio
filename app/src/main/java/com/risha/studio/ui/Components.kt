package com.risha.studio.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.runtime.*
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.combinedClickable
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** زر الهوية البرتقالي العريض مع دائرة السهم (كما في شاشات التعريف). */
@Composable
fun GradientButton(title: String, subtitle: String?, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Row(
        modifier
            .shadow(10.dp, RoundedCornerShape(50), ambientColor = Brand.SunnyOrange, spotColor = Brand.SunnyOrange)
            .clip(RoundedCornerShape(50))
            .background(Brand.buttonGradient)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = tr(title) }
            .padding(start = 26.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f, fill = false), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(title, color = Color.White, fontWeight = FontWeight.ExtraBold, fontSize = 20.sp, lineHeight = 22.sp)
            if (subtitle != null && !Lang.english) Text(subtitle, color = Color.White.copy(alpha = 0.92f), fontFamily = Poppins, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, lineHeight = 14.sp)
        }
        Spacer(Modifier.width(18.dp))
        Box(Modifier.size(48.dp).clip(CircleShape).background(Brand.Surface), contentAlignment = Alignment.Center) {
            Icon(Ic.Arrow, Brand.SunnyOrange, 24.dp)
        }
    }
}


/** نقاط الصفحات: الحالية شريط برتقالي ممدود. */
@Composable
fun PageDots(count: Int, current: Int, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        repeat(count) { i ->
            val w by animateDpAsState(if (i == current) 34.dp else 12.dp, label = "dot")
            val c by animateColorAsState(if (i == current) Brand.SunnyOrange else Brand.VividPurple.copy(alpha = 0.18f), label = "dotc")
            Box(Modifier.height(12.dp).width(w).clip(RoundedCornerShape(50)).background(c))
        }
    }
}

/** شارة صغيرة (مثل «خطوة 2 من 5»). */
@Composable
fun Pill(text: String, icon: Ic? = null, modifier: Modifier = Modifier) {
    Row(
        modifier.clip(RoundedCornerShape(50)).background(Brand.Surface.copy(alpha = 0.75f))
            .border(1.dp, Brand.SunnyOrange.copy(alpha = 0.35f), RoundedCornerShape(50))
            .padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) { Icon(icon, Brand.VividPurple, 16.dp); Spacer(Modifier.width(6.dp)) }
        Text(text, color = Brand.DeepPurple, fontWeight = FontWeight.Bold, fontSize = 14.sp)
    }
}

/** بطاقة ميزة صغيرة: دائرة ملوّنة بأيقونة + عنوان + وصف. */
@Composable
fun FeatureCard(icon: Ic, title: String, sub: String, colors: List<Color>, modifier: Modifier = Modifier) {
    // عمودياً حتى يتسع النص كاملاً على الشاشات الضيقة
    Column(
        modifier.shadow(4.dp, RoundedCornerShape(18.dp)).clip(RoundedCornerShape(18.dp)).background(Brand.Surface.copy(alpha = 0.9f)).padding(10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(32.dp).clip(CircleShape).background(Brush.linearGradient(colors)), contentAlignment = Alignment.Center) { Icon(icon, Color.White, 17.dp) }
        Spacer(Modifier.height(6.dp))
        Text(title, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 14.sp, maxLines = 1, textAlign = TextAlign.Center)
        Text(sub, color = Brand.Muted, fontSize = 11.sp, maxLines = 3, lineHeight = 16.sp, textAlign = TextAlign.Center)
    }
}

/** مربع أيقونة ملوّن (من شبكة أيقونات الهوية). */
@Composable
fun IconTile(icon: Ic, color: Color, size: Dp = 48.dp, selected: Boolean = false, label: String? = null, onClick: () -> Unit) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            Modifier.size(size).shadow(if (selected) 8.dp else 2.dp, RoundedCornerShape(size * 0.3f))
                .clip(RoundedCornerShape(size * 0.3f)).background(color)
                .then(if (selected) Modifier.border(3.dp, Color.White, RoundedCornerShape(size * 0.3f)) else Modifier)
                .clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = tr(label ?: icon.name) },
            contentAlignment = Alignment.Center,
        ) { Icon(icon, Color.White, size * 0.5f) }
        if (label != null) Text(label, fontSize = 11.sp, color = Brand.Charcoal, modifier = Modifier.padding(top = 3.dp), maxLines = 1)
    }
}

/** زر أداة للشاشات الفاتحة: نفس نظام الأزرار الموحد (مستطيل ناعم 3dp، خط برتقالي تحت المحدد، تلميح بالضغط المطول). */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun ToolButton(icon: Ic, label: String, selected: Boolean = false, enabled: Boolean = true, tint: Color = com.risha.studio.workspace.panelTitle(), onClick: () -> Unit) {
    var tip by remember { mutableStateOf(false) }
    Box {
        Box(
            Modifier.size(42.dp).coach(label).clip(RoundedCornerShape(3.dp))
                .background(if (selected) Color(0x14000000) else Color.Transparent)
                .drawBehind { if (selected) drawLine(Pro.Accent, androidx.compose.ui.geometry.Offset(size.width * 0.2f, size.height - 1.5.dp.toPx()), androidx.compose.ui.geometry.Offset(size.width * 0.8f, size.height - 1.5.dp.toPx()), 2.dp.toPx()) }
                .combinedClickable(enabled = enabled, role = Role.Button, onLongClick = { tip = true }, onClick = onClick)
                .semantics { contentDescription = tr(label) },
            contentAlignment = Alignment.Center,
        ) { Icon(icon, if (!enabled) tint.copy(alpha = 0.38f) else tint, 21.dp) }
        if (tip) androidx.compose.ui.window.Popup(alignment = Alignment.BottomCenter, offset = androidx.compose.ui.unit.IntOffset(0, 110), onDismissRequest = { tip = false }, properties = androidx.compose.ui.window.PopupProperties(focusable = true)) {
            Text(label, color = Color.White, fontSize = 12.sp, modifier = Modifier.clip(RoundedCornerShape(4.dp)).background(Color(0xFF111214)).padding(horizontal = 10.dp, vertical = 6.dp))
        }
    }
}

/** شعار «Roosha» بالتدرّج + «ريشة». */
@Composable
fun BrandWordmark(size: Int = 26, withArabic: Boolean = true, color: Color? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Roosha", style = TextStyle(brush = color?.let { androidx.compose.ui.graphics.SolidColor(it) } ?: Brand.logoGradient, fontFamily = Display, fontSize = (size * 1.12f).sp))
        if (withArabic && !Lang.english) {
            Spacer(Modifier.width(6.dp))
            Text("ريشة", style = TextStyle(brush = color?.let { androidx.compose.ui.graphics.SolidColor(Brand.Yolk) } ?: Brand.titleGradient, fontFamily = Display, fontSize = (size * 1.12f).sp))
        }
    }
}

@Composable
fun Card(modifier: Modifier = Modifier, padding: PaddingValues = PaddingValues(14.dp), content: @Composable () -> Unit) {
    Surface(modifier, shape = feather(20), color = Brand.Card, shadowElevation = 0.dp, border = BorderStroke(1.dp, Brand.Line)) {
        Box(Modifier.padding(padding)) { content() }
    }
}

/**
 * نافذة السؤال بكل التطبيق. نافذة Material ترسم نفسها من اليسار لليمين حتى لو التطبيق عربي،
 * فهاي نفس استعمالها بس باتجاه لغة التطبيق وبلون بطاقاته.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun AlertDialog(
    onDismissRequest: () -> Unit, confirmButton: @Composable () -> Unit, modifier: Modifier = Modifier, dismissButton: (@Composable () -> Unit)? = null,
    title: (@Composable () -> Unit)? = null, text: (@Composable () -> Unit)? = null, shape: androidx.compose.ui.graphics.Shape = RoundedCornerShape(22.dp),
    containerColor: Color = androidx.compose.material3.MaterialTheme.colorScheme.surface,
    properties: androidx.compose.ui.window.DialogProperties = androidx.compose.ui.window.DialogProperties(),
) {
    val dir = androidx.compose.ui.platform.LocalLayoutDirection.current
    val type = androidx.compose.material3.MaterialTheme.typography
    androidx.compose.material3.BasicAlertDialog(onDismissRequest, modifier, properties) {
        androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides dir) {
            Surface(shape = shape, color = containerColor) {
                Column(Modifier.padding(horizontal = 20.dp, vertical = 16.dp)) {
                    if (title != null) { androidx.compose.material3.ProvideTextStyle(type.titleLarge, title); Spacer(Modifier.height(10.dp)) }
                    if (text != null) Box(Modifier.weight(1f, fill = false)) { androidx.compose.material3.ProvideTextStyle(type.bodyMedium, text) }
                    Row(Modifier.padding(top = 8.dp).align(Alignment.End), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        dismissButton?.invoke(); confirmButton()
                    }
                }
            }
        }
    }
}

@Composable
fun ConfirmDialog(title: String, text: String, confirm: String, danger: Boolean = true, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title, fontWeight = FontWeight.ExtraBold) },
        text = { Text(text, textAlign = TextAlign.Start) },
        confirmButton = { TextButton(onClick = { onConfirm(); onDismiss() }) { Text(confirm, color = if (danger) Brand.RoosterRed else Brand.SunnyOrange, fontWeight = FontWeight.Bold) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء", color = Brand.Muted) } },
        containerColor = Brand.Card,
    )
}

/** لمسة على مكان فارغ تنزّل الكيبورد (وما تسد النافذة ولا تضيع الكتابة). */
@Composable
fun Modifier.tapHidesKeyboard(): Modifier {
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    val kb = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    return this.pointerInput(Unit) { detectTapGestures { focus.clearFocus(); kb?.hide() } }
}

/** زر «تم» بالكيبورد ينزّله. */
@Composable
fun doneKeyboard(): androidx.compose.foundation.text.KeyboardActions {
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    val kb = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    return androidx.compose.foundation.text.KeyboardActions(onDone = { focus.clearFocus(); kb?.hide() })
}

/** نافذة بيها كتابة: تنسد بأزرارها أو بزر الرجوع بس. */
val WritingDialog = androidx.compose.ui.window.DialogProperties(dismissOnClickOutside = false)

/** نافذة حرة تبقى من اليمين لليسار مثل باقي التطبيق (نافذة كومبوز العادية تاخذ اتجاه لغة الجهاز). */
@Composable
fun Dialog(onDismissRequest: () -> Unit, properties: androidx.compose.ui.window.DialogProperties = androidx.compose.ui.window.DialogProperties(), content: @Composable () -> Unit) {
    val dir = androidx.compose.ui.platform.LocalLayoutDirection.current
    androidx.compose.ui.window.Dialog(onDismissRequest, properties) {
        androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides dir, content = content)
    }
}

/** ضغطة حيّة: الزر ينكبس ويرجع بنابض. */
@Composable
fun Modifier.press(enabled: Boolean = true, onClick: () -> Unit): Modifier {
    val src = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val down by src.collectIsPressedAsState()
    val k by androidx.compose.animation.core.animateFloatAsState(if (down) 0.95f else 1f, androidx.compose.animation.core.spring(0.45f, 700f), label = "press")
    return this.graphicsLayer { scaleX = k; scaleY = k }.clickable(src, null, enabled, role = Role.Button, onClick = onClick)
}

/** شريط ثقوب ورق التحريك: العلامة المتكررة بهوية ريشة. */
@Composable
fun PegStrip(modifier: Modifier = Modifier, color: Color = Brand.Line) = androidx.compose.foundation.Canvas(modifier.size(96.dp, 10.dp)) {
    val h = size.height; val r = androidx.compose.ui.geometry.CornerRadius(h / 2)
    drawRoundRect(color, androidx.compose.ui.geometry.Offset(0f, h * 0.15f), androidx.compose.ui.geometry.Size(h * 2.6f, h * 0.7f), r)
    drawCircle(color, h / 2, androidx.compose.ui.geometry.Offset(size.width / 2, h / 2))
    drawRoundRect(color, androidx.compose.ui.geometry.Offset(size.width - h * 2.6f, h * 0.15f), androidx.compose.ui.geometry.Size(h * 2.6f, h * 0.7f), r)
}

/** رأس الأقسام الخارجية: بطاقة بتدرّج بنفسجي، عنوان أبيض وشرح، وتحتها أي أزرار. */
@Composable
fun HeroHeader(title: String, subtitle: String, modifier: Modifier = Modifier, end: @Composable () -> Unit = {}) {
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(Brand.heroGradient).padding(18.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = androidx.compose.material3.MaterialTheme.typography.headlineLarge, color = Color.White, modifier = Modifier.weight(1f))
            end()
        }
        Text(subtitle, color = Color(0xE6FFFFFF), fontSize = 13.sp, modifier = Modifier.padding(top = 4.dp))
    }
}
