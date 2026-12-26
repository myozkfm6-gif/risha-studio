@file:OptIn(androidx.compose.ui.text.ExperimentalTextApi::class)
package com.risha.studio.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.R

/** لوحة ألوان هوية ريشة (من لوحة الهوية المرفقة). */
object Brand {
    /** وضع الألوان الحالي (فاتح أو غامق): يتغير من الإعدادات وكل الشاشات تتلون من جديد. */
    var dark by androidx.compose.runtime.mutableStateOf(false)

    // الهوية: ورق رسم + حبر + ثلاثة ألوان من الديك (العرف، المنقار، الذيل) وأزرق قلم المسودة. ألوان صريحة بدون تدرجات.
    val SunnyOrange = Color(0xFFDC3A30)
    val RoosterRed = Color(0xFFD3273E)
    val Yolk = Color(0xFFFFB52E)
    val DeepPurple get() = if (dark) Color(0xFFF2F4F5) else Color(0xFF1B2430)
    val VividPurple get() = if (dark) Color(0xFFE58BA6) else Color(0xFF8E1B4A)
    val SkyBlue = Color(0xFF2B7FC4)
    val SoftPeach get() = if (dark) Color(0xFF26303B) else Color(0xFFE2EAE9)
    val Charcoal get() = if (dark) Color(0xFFE8ECEF) else Color(0xFF222C38)

    val Cream get() = if (dark) Color(0xFF11161D) else Color(0xFFF1F5F4)
    val Card get() = if (dark) Color(0xFF1A212A) else Color(0xFFFBFDFC)
    /** خلفية العناصر البيضاء (أزرار وبطاقات صغيرة). */
    val Surface get() = if (dark) Color(0xFF212A35) else Color.White
    val Line get() = if (dark) Color(0x2EFFFFFF) else Color(0x1F1B2430)
    val Muted get() = if (dark) Color(0xFF9AA7B4) else Color(0xFF5E6B78)
    /** لوح الحبر: بطاقة غامقة بالوضعين. */
    val Ink = Color(0xFF1B2430)

    val buttonGradient: Brush = androidx.compose.ui.graphics.SolidColor(SunnyOrange)
    val titleGradient: Brush get() = androidx.compose.ui.graphics.SolidColor(SunnyOrange)
    val logoGradient: Brush get() = androidx.compose.ui.graphics.SolidColor(DeepPurple)
    val bgGradient: Brush get() = androidx.compose.ui.graphics.SolidColor(Cream)

    /** ألوان الأيقونات في لوحة الهوية (مربعات ملوّنة). */
    val iconTiles = listOf(SunnyOrange, SkyBlue, VividPurple, Color(0xFF2F8F6B), Yolk, SunnyOrange, SkyBlue, VividPurple)

    /** لوحة ألوان الرسم الافتراضية. */
    val paintPalette = listOf(
        0xFF2B2333, 0xFFFFFFFF, 0xFFF43D4E, 0xFFFF8A1E, 0xFFFFC93C, 0xFF7BC74D,
        0xFF2EA8E6, 0xFF3B5BDB, 0xFF9B2C7A, 0xFF5B124F, 0xFFFFE8D6, 0xFF8D5A3B,
    ).map { it.toInt() }
}

private val cairo = FontFamily(
    Font(R.font.plex_regular, FontWeight.Normal), Font(R.font.plex_regular, FontWeight.Medium), Font(R.font.plex_semibold, FontWeight.SemiBold),
    Font(R.font.plex_bold, FontWeight.Bold), Font(R.font.plex_bold, FontWeight.ExtraBold), Font(R.font.plex_bold, FontWeight.Black),
)
/** خط العناوين: عريض ومرح مثل بوسترات أفلام الكارتون. */
val Display = FontFamily(Font(R.font.lalezar, FontWeight.Normal))
/** زوايا «ريشة»: ثلاث زوايا دائرية وزاوية حادة مثل سن الريشة. */
fun feather(r: Int = 22) = androidx.compose.foundation.shape.RoundedCornerShape(topStart = r.dp, topEnd = r.dp, bottomEnd = r.dp, bottomStart = 4.dp)
val Poppins = FontFamily(Font(R.font.poppins_semibold, FontWeight.SemiBold), Font(R.font.poppins_bold, FontWeight.Bold))
val Cairo = cairo

private val typography = Typography().let { t ->
    fun TextStyle.c() = copy(fontFamily = cairo)
    fun TextStyle.d() = copy(fontFamily = Display, fontWeight = FontWeight.Normal)
    Typography(
        displayLarge = t.displayLarge.c(), displayMedium = t.displayMedium.c(), displaySmall = t.displaySmall.c(),
        headlineLarge = t.headlineLarge.d(), headlineMedium = t.headlineMedium.d(),
        headlineSmall = t.headlineSmall.c().copy(fontWeight = FontWeight.Bold),
        titleLarge = t.titleLarge.d(), titleMedium = t.titleMedium.c().copy(fontWeight = FontWeight.Bold),
        titleSmall = t.titleSmall.c().copy(fontWeight = FontWeight.Bold),
        bodyLarge = t.bodyLarge.c(), bodyMedium = t.bodyMedium.c(), bodySmall = t.bodySmall.c(),
        labelLarge = t.labelLarge.c().copy(fontWeight = FontWeight.Bold), labelMedium = t.labelMedium.c().copy(fontWeight = FontWeight.SemiBold),
        labelSmall = t.labelSmall.c().copy(fontSize = 11.sp),
    )
}

/** إعدادات النظام: وضع الألوان (0 = مثل الجوال، 1 = فاتح، 2 = غامق). */
object ThemePrefs {
    var mode by androidx.compose.runtime.mutableIntStateOf(0)
    fun load(ctx: android.content.Context) { mode = ctx.getSharedPreferences("risha", 0).getInt("theme_mode", 0) }
    fun set(ctx: android.content.Context, m: Int) { mode = m; ctx.getSharedPreferences("risha", 0).edit().putInt("theme_mode", m).apply() }
}

@Composable
fun RishaTheme(content: @Composable () -> Unit) {
    val sys = androidx.compose.foundation.isSystemInDarkTheme()
    val dark = when (ThemePrefs.mode) { 1 -> false; 2 -> true; else -> sys }
    Brand.dark = dark
    val scheme = if (dark) androidx.compose.material3.darkColorScheme(
        primary = Brand.SunnyOrange, onPrimary = Color.White,
        secondary = Brand.VividPurple, onSecondary = Color.White,
        tertiary = Brand.SkyBlue, error = Brand.RoosterRed,
        background = Brand.Cream, onBackground = Brand.Charcoal,
        surface = Brand.Card, onSurface = Brand.Charcoal,
        surfaceVariant = Brand.SoftPeach, onSurfaceVariant = Brand.DeepPurple,
        outline = Brand.Line,
    ) else lightColorScheme(
        primary = Brand.SunnyOrange, onPrimary = Color.White,
        secondary = Brand.VividPurple, onSecondary = Color.White,
        tertiary = Brand.SkyBlue,
        error = Brand.RoosterRed,
        background = Brand.Cream, onBackground = Brand.Charcoal,
        surface = Brand.Card, onSurface = Brand.Charcoal,
        surfaceVariant = Brand.SoftPeach, onSurfaceVariant = Brand.DeepPurple,
        outline = Brand.Line,
    )
    MaterialTheme(colorScheme = scheme, typography = typography) {
        CompositionLocalProvider(LocalLayoutDirection provides if (Lang.english) LayoutDirection.Ltr else LayoutDirection.Rtl,
            androidx.compose.material3.LocalContentColor provides Brand.Charcoal) { content() } // نص بلا لون محدد: يبين بالغامق والفاتح
    }
}
