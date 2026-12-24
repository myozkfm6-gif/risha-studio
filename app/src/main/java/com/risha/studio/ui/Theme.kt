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
import androidx.compose.ui.unit.sp
import com.risha.studio.R

/** لوحة ألوان هوية ريشة (من لوحة الهوية المرفقة). */
object Brand {
    /** وضع الألوان الحالي (فاتح أو غامق): يتغير من الإعدادات وكل الشاشات تتلون من جديد. */
    var dark by androidx.compose.runtime.mutableStateOf(false)

    val SunnyOrange = Color(0xFFFF8A1E)
    val RoosterRed = Color(0xFFF43D4E)
    val DeepPurple get() = if (dark) Color(0xFFE6A6D6) else Color(0xFF5B124F)
    val VividPurple get() = if (dark) Color(0xFFC75BA8) else Color(0xFF9B2C7A)
    val SkyBlue = Color(0xFF2EA8E6)
    val SoftPeach get() = if (dark) Color(0xFF3A2C36) else Color(0xFFFFE8D6)
    val Charcoal get() = if (dark) Color(0xFFF1E9EF) else Color(0xFF2B2333)

    val Cream get() = if (dark) Color(0xFF17141A) else Color(0xFFFDF3EA)
    val Card get() = if (dark) Color(0xFF242029) else Color(0xFFFFFBF7)
    /** خلفية العناصر البيضاء (أزرار وبطاقات صغيرة). */
    val Surface get() = if (dark) Color(0xFF2C2731) else Color.White
    val Line get() = if (dark) Color(0x33FFFFFF) else Color(0x1F5B124F)
    val Muted get() = if (dark) Color(0xFFB3A3B0) else Color(0xFF7A6478)

    val buttonGradient = Brush.horizontalGradient(listOf(Color(0xFFFF9A2E), Color(0xFFFF5F3C)))
    val titleGradient get() = Brush.horizontalGradient(listOf(SunnyOrange, RoosterRed, VividPurple))
    val logoGradient get() = Brush.horizontalGradient(listOf(DeepPurple, RoosterRed, SunnyOrange))
    val bgGradient get() = if (dark) Brush.verticalGradient(listOf(Color(0xFF1C1820), Color(0xFF141116))) else Brush.verticalGradient(listOf(Color(0xFFFFF6EE), Color(0xFFFDEBDD)))

    /** ألوان الأيقونات في لوحة الهوية (مربعات ملوّنة). */
    val iconTiles = listOf(SunnyOrange, VividPurple, RoosterRed, Color(0xFFFF6F91), SkyBlue, SunnyOrange, VividPurple, SkyBlue)

    /** لوحة ألوان الرسم الافتراضية. */
    val paintPalette = listOf(
        0xFF2B2333, 0xFFFFFFFF, 0xFFF43D4E, 0xFFFF8A1E, 0xFFFFC93C, 0xFF7BC74D,
        0xFF2EA8E6, 0xFF3B5BDB, 0xFF9B2C7A, 0xFF5B124F, 0xFFFFE8D6, 0xFF8D5A3B,
    ).map { it.toInt() }
}

private val cairo = FontFamily(
    Font(R.font.cairo, FontWeight.Normal, variationSettings = FontVariation.Settings(FontVariation.weight(400))),
    Font(R.font.cairo, FontWeight.Medium, variationSettings = FontVariation.Settings(FontVariation.weight(500))),
    Font(R.font.cairo, FontWeight.SemiBold, variationSettings = FontVariation.Settings(FontVariation.weight(600))),
    Font(R.font.cairo, FontWeight.Bold, variationSettings = FontVariation.Settings(FontVariation.weight(700))),
    Font(R.font.cairo, FontWeight.ExtraBold, variationSettings = FontVariation.Settings(FontVariation.weight(800))),
    Font(R.font.cairo, FontWeight.Black, variationSettings = FontVariation.Settings(FontVariation.weight(900))),
)
val Poppins = FontFamily(Font(R.font.poppins_semibold, FontWeight.SemiBold), Font(R.font.poppins_bold, FontWeight.Bold))
val Cairo = cairo

private val typography = Typography().let { t ->
    fun TextStyle.c() = copy(fontFamily = cairo)
    Typography(
        displayLarge = t.displayLarge.c(), displayMedium = t.displayMedium.c(), displaySmall = t.displaySmall.c(),
        headlineLarge = t.headlineLarge.c().copy(fontWeight = FontWeight.ExtraBold), headlineMedium = t.headlineMedium.c().copy(fontWeight = FontWeight.ExtraBold),
        headlineSmall = t.headlineSmall.c().copy(fontWeight = FontWeight.Bold),
        titleLarge = t.titleLarge.c().copy(fontWeight = FontWeight.Bold), titleMedium = t.titleMedium.c().copy(fontWeight = FontWeight.Bold),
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
        CompositionLocalProvider(LocalLayoutDirection provides if (Lang.english) LayoutDirection.Ltr else LayoutDirection.Rtl) { content() }
    }
}
