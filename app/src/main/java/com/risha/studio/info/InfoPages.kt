package com.risha.studio.info

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Dialog
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.home.Examples
import com.risha.studio.ui.*

/** إعدادات التطبيق المحفوظة. */
object Prefs {
    private fun p(ctx: Context) = ctx.getSharedPreferences("risha", Context.MODE_PRIVATE)
    fun landscape(ctx: Context) = p(ctx).getBoolean("landscape_workspace", true)
    fun setLandscape(ctx: Context, v: Boolean) = p(ctx).edit().putBoolean("landscape_workspace", v).apply()
    fun autosave(ctx: Context) = p(ctx).getBoolean("autosave", true)
    fun setAutosave(ctx: Context, v: Boolean) = p(ctx).edit().putBoolean("autosave", v).apply()
}

private val PAGES = linkedMapOf(
    "settings" to "الإعدادات", "about" to "من نحن", "policy" to "سياسة الاستخدام", "privacy" to "الخصوصية",
    "licenses" to "التراخيص والمصادر", "shortcuts" to "دليل الاستخدام",
)

/** صفحة كاملة: الإعدادات، من نحن، السياسات، التراخيص، دليل الاستخدام. */
@Composable
fun InfoScreen(start: String, onClose: () -> Unit) {
    var page by remember { mutableStateOf(start) }
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false)) {
        Column(Modifier.fillMaxSize().background(Brand.Cream).systemBarsPadding()) {
            Row(Modifier.fillMaxWidth().padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
                ToolButton(Ic.Back, "رجوع", onClick = onClose)
                Text(PAGES[page] ?: "", fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 18.sp, modifier = Modifier.weight(1f))
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp).horizontalScrollCompat(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PAGES.forEach { (k, v) -> FilterChip(page == k, { page = k }, { Text(v, fontSize = 12.sp) }) }
            }
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                when (page) {
                    "settings" -> SettingsPage()
                    "about" -> Para(ABOUT)
                    "policy" -> Para(POLICY)
                    "privacy" -> Para(PRIVACY)
                    "licenses" -> LicensesPage()
                    "shortcuts" -> Para(GUIDE)
                }
            }
        }
    }
}

@Composable
private fun Modifier.horizontalScrollCompat(): Modifier = this.then(Modifier.horizontalScroll(rememberScrollState()))

@Composable
private fun Para(t: String) {
    com.risha.studio.ui.tr(t).trim().split("\n\n").forEach { block ->
        val lines = block.lines()
        if (lines.first().startsWith("# ")) {
            Text(lines.first().removePrefix("# "), fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 16.sp, modifier = Modifier.padding(top = 10.dp, bottom = 4.dp))
            if (lines.size > 1) Text(lines.drop(1).joinToString("\n"), fontSize = 14.sp, lineHeight = 22.sp)
        } else Text(block, fontSize = 14.sp, lineHeight = 22.sp, modifier = Modifier.padding(bottom = 8.dp))
    }
}

@Composable
private fun SettingsPage() {
    val ctx = LocalContext.current
    var land by remember { mutableStateOf(Prefs.landscape(ctx)) }
    var auto by remember { mutableStateOf(Prefs.autosave(ctx)) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("فتح مساحة العمل بالعرضي", fontWeight = FontWeight.Bold)
            Text("الشاشة تلف أفقياً تلقائياً أول ما تدخل للرسم والتحريك (مثل برامج التحريك الاحترافية).", fontSize = 12.sp, color = Brand.Muted)
        }
        Switch(land, { land = it; Prefs.setLandscape(ctx, it) })
    }
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("حفظ تلقائي عند الخروج", fontWeight = FontWeight.Bold)
            Text("يحفظ المشروع لما تطلع من التطبيق أو تقفل الشاشة.", fontSize = 12.sp, color = Brand.Muted)
        }
        Switch(auto, { auto = it; Prefs.setAutosave(ctx, it) })
    }
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    com.risha.studio.ui.LangChooser()
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    var again by remember { mutableStateOf(!com.risha.studio.workspace.Lesson.done(ctx)) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("درس البداية", fontWeight = FontWeight.Bold)
            Text("يظهر بالشاشة الرئيسية ويعلّمك الأساسيات على شخصية حقيقية.", fontSize = 12.sp, color = Brand.Muted)
        }
        Switch(again, { again = it; if (it) com.risha.studio.workspace.Lesson.again(ctx) else com.risha.studio.workspace.Lesson.finish(ctx) })
    }
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    // ألوان التطبيق
    Text("ألوان التطبيق", fontWeight = FontWeight.Bold)
    Text("فاتح، غامق، أو يتبع إعداد الجوال.", fontSize = 12.sp, color = Brand.Muted)
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf(0 to "مثل الجوال", 1 to "فاتح", 2 to "غامق").forEach { (m, l) ->
            FilterChip(com.risha.studio.ui.ThemePrefs.mode == m, { com.risha.studio.ui.ThemePrefs.set(ctx, m) }, { Text(l) })
        }
    }
    var wsLight by remember { mutableStateOf(com.risha.studio.ui.Pro.light) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("مساحة الرسم فاتحة", fontWeight = FontWeight.Bold)
            Text("بالوضع الفاتح، أشرطة مساحة الرسم تصير فاتحة بدل الغامقة.", fontSize = 12.sp, color = Brand.Muted)
        }
        Switch(wsLight, { wsLight = it; com.risha.studio.ui.Pro.light = it; ctx.getSharedPreferences("risha", 0).edit().putBoolean("ws_light", it).apply() })
    }
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    var bub by remember { mutableStateOf(com.risha.studio.bubble.Bubble.enabled(ctx)) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("فقاعة ريشة العائمة", fontWeight = FontWeight.Bold)
            Text("حرف R يرمش فوق كل التطبيقات ويبقى شغال طول الوقت. لمسة تفتح ريشة، سحب يحركها، ضغطة مطولة توقفها. تحتاج إذن «الظهور فوق التطبيقات».", fontSize = 12.sp, color = Brand.Muted)
        }
        Switch(bub, { bub = com.risha.studio.bubble.Bubble.set(ctx, it) && it })
    }
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    // حالة الرسم بكرت الشاشة: معلومات حقيقية من الجهاز، مو وعود
    val gpu = remember { GpuInfo.read(ctx) }
    Text("الرسم بكرت الشاشة", fontWeight = FontWeight.Bold)
    Text(gpu, fontSize = 12.sp, color = Brand.Muted)
    HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Brand.Line)
    val ver = runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull() ?: ""
    Text("الإصدار $ver", color = Brand.Muted, fontSize = 13.sp)
    Text("مكان المشاريع: ذاكرة التطبيق الداخلية (projects).", color = Brand.Muted, fontSize = 13.sp)
}

@Composable
private fun LicensesPage() {
    Para(LICENSES_HEAD)
    Examples.items.groupBy { it.credit }.forEach { (c, l) ->
        Row(Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(10.dp)).background(Brand.Surface).padding(10.dp)) {
            Column {
                Text(c, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                Text("${l.first().license} · ${l.size} مثال: " + l.joinToString("، ") { it.title.substringBefore(" —") }, fontSize = 12.sp, color = Brand.Muted)
            }
        }
    }
    Para(LICENSES_TAIL)
}

private const val ABOUT = """
# ريشة
ريشة استوديو رسم وتحريك ثنائي الأبعاد للأندرويد. المحرك مكتوب من الصفر بلغة Rust، والواجهة بـJetpack Compose، وكل الرسم والتحريك يصير على جهازك.

# شنو تكدر تسوي
ترسم بطبقات وفرش تحس بالضغط، وتبني هيكل عظمي تلقائياً لأي شخصية (إنسان، حيوان، طير…)، وتحركها بالعصي الدائرية أو بالمفاتيح أو بالحركات الجاهزة، وبعدين تصدر فيديو MP4 أو GIF أو صور.

# الفكرة
أداة احترافية بالعربي، مصممة للمس والجوال من الأساس، وتحترم ملكية الفنان لشغله.
"""

private const val POLICY = """
# الاستخدام المسموح
تكدر تستعمل ريشة لإنشاء رسومات ومقاطع متحركة لنفسك أو لشغلك أو للنشر التجاري. الشغل الي تسويه ملكك أنت.

# الأمثلة المرفقة
الأمثلة المرفقة بالتطبيق إلها تراخيصها الخاصة (مذكورة بصفحة التراخيص). التزم بشروط كل ترخيص إذا استعملتها بشغلك، مثل ذكر المصدر لما الترخيص يطلب.

# الممنوع
ممنوع استعمال ريشة لإنتاج محتوى ينتهك حقوق الآخرين، أو يتضمن تشهير أو انتحال شخصية حقيقية، أو أي محتوى مخالف للقانون.

# المسؤولية
ريشة تنقدم «كما هي». احتفظ بنسخ احتياطية من مشاريعك المهمة (التصدير بصيغة .risha يحفظ المشروع كامل).
"""

private const val PRIVACY = """
# بياناتك على جهازك
كل مشاريعك ورسوماتك تنحفظ بذاكرة التطبيق على جهازك. ريشة ما تطلب حساب ولا ترفع مشاريعك لأي مكان.

# الصلاحيات
التطبيق ما يطلب الموقع ولا جهات الاتصال. الكاميرا والمايك ينطلبون بس لما تفتح ميزة تحتاجهم: تحريك الشخصية بوجهك وجسمك، لقطة الكاميرا، تصوير رسمتك، أو تسجيل الصوت. الصورة والصوت ينحسبون على جوالك وما ينرفعون لأي مكان.
الملفات الي تصدرها تنحفظ بمجلد Risha بالصور أو الأفلام أو التنزيلات، ولما تستورد ملف تختاره أنت بنفسك.

# الإشعارات
ريشة تستلم إشعارات وأخبار من صاحبها عبر خدمة Firebase من گوگل، وهي تنطي جهازك رقم عشوائي حتى يوصله الإشعار. ما ينرسل اسمك ولا رسوماتك. تگدر تطفيها من إعدادات الموبايل بأي وقت.
# الإحصائيات
حتى نعرف شنو يعجب الناس، خدمة Google Analytics تحسب استعمال التطبيق ومشاهدة الإعلانات والضغط عليها، ويا نوع الجهاز والبلد التقريبي. بدون اسمك ولا رسوماتك ولا معرّف الإعلانات.
# الإنترنت
المحرك يشتغل بدون إنترنت. قارئ الوجه والجسم والأصابع ينزل مرة وحدة أول ما تستعمله، وبعدها يشتغل بدون نت. الميزات الي تحتاج سيرفر (مثل بوت تيليجرام) تنذكر بوضوح قبل الاستعمال، وما ترسل إلا الي تختاره أنت.

# الحذف
حذف المشروع من التطبيق يحذفه نهائياً من الجهاز. حذف التطبيق يحذف كل المشاريع الداخلية.
"""

private const val LICENSES_HEAD = """
# المحرك والواجهة
محرك ريشة وواجهته مكتوبة من الصفر لهذا المشروع.

# مصادر الأمثلة
"""

private const val LICENSES_TAIL = """
# الخطوط
خطوط Lalezar وIBM Plex Sans Arabic وCairo وPoppins — رخصة SIL Open Font License 1.1.

# مكتبات
Jetpack Compose وAndroidX (Apache 2.0)، serde وzip وpng وjni بلغة Rust (MIT/Apache 2.0).

فك ملفات RAR يستعمل مصدر UnRAR من Alexander L. Roshal (مجاني لفك الأرشيف؛ ما ينستعمل لصنع برنامج ضغط RAR).
"""

private const val GUIDE = """
# الأوضاع
رسم: الفرش والأدوات والطبقات. عظام: بناء الهيكل وربط الطبقات والعصي. تحريك: تحريك العظام وتسجيل المفاتيح.

# الإيماءات
إصبع واحد يرسم أو يحرك الأداة. إصبعين: تكبير وتحريك ودوران اللوحة. قلم ستايلس يحس بالضغط.

# الحركات الجاهزة
من الشريط الثالث «حركات جاهزة»: اختار مشي أو ركض أو قفز… وحدد المدة، وريشة تكتب المفاتيح على العظام.

# العصي الدائرية
اسحب مقبض العصا بوضع التحريك: ينسجل مفتاح بالإطار الحالي. نقرتين ترجعها للوسط.
"""

/** يقرا من الجهاز: هل الشاشة تنرسم بكرت الشاشة، ومستوى دعم Vulkan. أندرويد هو الي يختار Vulkan أو OpenGL للرسم، التطبيق ما يقدر يفرضه. */
object GpuInfo {
    fun read(ctx: android.content.Context): String {
        val pm = ctx.packageManager
        val act = ctx as? android.app.Activity
        val hw = act?.window?.decorView?.isHardwareAccelerated == true
        val vkLevel = pm.systemAvailableFeatures.orEmpty().firstOrNull { it.name == android.content.pm.PackageManager.FEATURE_VULKAN_HARDWARE_LEVEL }?.version ?: -1
        val vkVer = pm.systemAvailableFeatures.orEmpty().firstOrNull { it.name == android.content.pm.PackageManager.FEATURE_VULKAN_HARDWARE_VERSION }?.version ?: 0
        val vk = if (vkLevel >= 0) "يدعم Vulkan ${vkVer shr 22}.${(vkVer shr 12) and 0x3FF} (مستوى $vkLevel)" else "ما يدعم Vulkan"
        val disp = act?.display ?: @Suppress("DEPRECATION") act?.windowManager?.defaultDisplay
        val hz = disp?.supportedModes?.maxOfOrNull { it.refreshRate }?.toInt() ?: 60
        return (if (hw) "اللوحة تنرسم بكرت الشاشة (تسريع العتاد شغال)." else "تسريع العتاد مطفي بهذي الشاشة.") +
            " جوالك $vk؛ أندرويد يختار Vulkan أو OpenGL للرسم تلقائياً. شاشتك لحد $hz إطار/ثانية والتشغيل يمشي على سرعتها."
    }
}
