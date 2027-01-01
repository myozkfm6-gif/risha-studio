package com.risha.studio.workspace

import android.graphics.Bitmap
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import com.risha.studio.ui.Text
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

/** صورة مصغرة لقائمة رسم جاهزة (لمنتقي الرسمات ومكتبة الوضعيات). */
fun thumbOf(st: WorkState, list: FloatArray, width: Int = 180): Bitmap {
    val s = st.project.summary
    val k = width.toFloat() / s.width.coerceAtLeast(1)
    val bmp = Bitmap.createBitmap(width, (s.height * k).toInt().coerceIn(1, width * 3), Bitmap.Config.ARGB_8888)
    val c = android.graphics.Canvas(bmp)
    c.drawColor(s.background)
    c.scale(k, k)
    Renderer().draw(c, list, st.project::bitmap)
    return bmp
}

/** صورة الوضعية المحفوظة: نطبقها بمعاملة ونرسم ونرجع، فالمشروع ما يتغير. */
fun poseThumb(st: WorkState, index: Int): Bitmap? = runCatching {
    st.project.begin()
    try {
        st.project.call("apply_pose", obj("index" to index, "frame" to st.frame, "blend" to 1.0))
        thumbOf(st, st.project.drawList(st.frame.toFloat()))
    } finally { st.project.rollback() }
}.getOrNull()

private fun moreInfo(st: WorkState): JSONObject = runCatching { st.project.call("more_get", JSONObject(), touch = false) as JSONObject }.getOrDefault(JSONObject())

private fun WorkState.act(method: String, args: JSONObject, done: String = "تم") {
    if (run { project.call(method, args) }) { message = done; touch() }
}

@Composable
private fun Head(t: String, hint: String = "") {
    Text(t, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 15.sp, modifier = Modifier.padding(top = 12.dp))
    if (hint.isNotEmpty()) Text(hint, fontSize = 11.sp, color = Brand.Muted)
}

@Composable
private fun Chips(content: @Composable RowScope.() -> Unit) =
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), content = content)

@Composable
private fun Btn(t: String, enabled: Boolean = true, on: () -> Unit) = AssistChip(on, { Text(t, fontSize = 12.sp) }, enabled = enabled)

/** قائمة اختيار صغيرة (عظمة أو طبقة أو عصا). */
@Composable
private fun Pick(label: String, items: List<Pair<Long, String>>, value: Long, on: (Long) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        Btn("${com.risha.studio.ui.tr(label)}: ${com.risha.studio.ui.tr(items.firstOrNull { it.first == value }?.second ?: "اختار")} ▾") { open = true }
        DropdownMenu(open, { open = false }) { items.forEach { (id, n) -> DropdownMenuItem({ Text(n) }, { open = false; on(id) }) } }
    }
}

@Composable
private fun Slide(label: String, v: Float, range: ClosedFloatingPointRange<Float>, text: String = "%.1f".format(v), on: (Float) -> Unit) = LabeledSlider(label, v, range, text, on)

private val TABS = listOf("رسم", "إطارات", "عظام", "مؤثرات", "إنتاج", "تنظيم")

@Composable
fun MoreFeaturesDialog(st: WorkState, onClose: () -> Unit) {
    var tab by remember { mutableIntStateOf(st.moreTab) }
    var rev by remember { mutableIntStateOf(0) }
    val more = remember(rev, st.tick) { moreInfo(st) }
    com.risha.studio.ui.Dialog(onClose) {
        Surface(shape = RoundedCornerShape(24.dp), color = Brand.Card) {
            Column(Modifier.widthIn(max = 560.dp).heightIn(max = (androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * 0.9f).dp).padding(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("ميزات إضافية", fontSize = 20.sp, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, modifier = Modifier.weight(1f))
                    Text("إطار ${st.frame + 1}", fontSize = 12.sp, color = Brand.Muted)
                    ToolButton(Ic.Close, "إغلاق", onClick = onClose)
                }
                Chips { TABS.forEachIndexed { i, t -> FilterChip(tab == i, { tab = i; st.moreTab = i }, { Text(t, fontSize = 13.sp) }) } }
                st.message?.let { Text(it, fontSize = 12.sp, color = Brand.RoosterRed) }
                Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    when (tab) {
                        0 -> DrawTab(st, more)
                        1 -> FramesTab(st, more, onClose)
                        2 -> RigTab(st, more)
                        3 -> FxTab(st, more)
                        4 -> ProductionTab(st, more, onClose)
                        else -> OrganizeTab(st, more, onClose)
                    }
                    Spacer(Modifier.height(8.dp))
                }
                LaunchedEffect(st.tick) { rev++ }
            }
        }
    }
}

// ───────────── الرسم ─────────────
@Composable
private fun ColumnScope.DrawTab(st: WorkState, more: JSONObject) {
    val sel = st.selIds
    val ids = JSONArray(sel)
    fun a() = obj("layer" to st.layerId, "frame" to st.frame, "ids" to ids)
    Text(if (sel.isEmpty()) "حدد خطوط بأداة «تحديد» حتى تشتغل الأدوات الي تحتاج تحديد." else "${sel.size} خط محدد", fontSize = 12.sp, color = Brand.Muted)

    Head("تدرج اللون على طول الخط")
    var mid by remember { mutableStateOf(false) }
    val ramps = listOf("نار" to listOf(0xFFFFD23F, 0xFFF43D4E), "بحر" to listOf(0xFF2EA8E6, 0xFF1B2A6B), "عشب" to listOf(0xFFC6E94F, 0xFF1F7A3A),
        "غروب" to listOf(0xFFFFB347, 0xFFE0457B, 0xFF5B2A86), "قوس قزح" to listOf(0xFFF43D4E, 0xFFFFC93C, 0xFF2FA35A, 0xFF2EA8E6, 0xFF7E57C2))
    Chips {
        ramps.forEach { (n, c) -> Btn(n, sel.isNotEmpty()) { st.act("line_gradient", obj("ids" to ids, "colors" to JSONArray(c.map { it.toInt().toLong() and 0xFFFFFFFFL }))) } }
        Btn("من لوني للأبيض", sel.isNotEmpty()) { st.act("line_gradient", obj("ids" to ids, "colors" to JSONArray(listOf(st.color.toLong() and 0xFFFFFFFFL, 0xFFFFFFFFL)))) }
        Btn("شيل التدرج", sel.isNotEmpty()) { st.act("line_gradient", obj("ids" to ids, "colors" to JSONArray())) }
    }

    Head("طبقات الخط والظل")
    Chips {
        Btn("افصل الخط عن اللون") { st.act("split_line_color", obj("layer" to st.layerId), "صار الخط بطبقة فوق اللون") }
        Btn("طبقة ظل مقصوصة") { st.run { val r = st.project.call("clip_layer_new", obj("layer" to st.layerId, "kind" to "shadow")) as JSONObject; st.layerId = r.getLong("layer"); st.message = "ارسم الظل: ما يطلع برا الطبقة" } }
        Btn("طبقة لمعة مقصوصة") { st.run { val r = st.project.call("clip_layer_new", obj("layer" to st.layerId, "kind" to "light")) as JSONObject; st.layerId = r.getLong("layer"); st.message = "ارسم اللمعة: ما تطلع برا الطبقة" } }
    }

    Head("حافة ناعمة وظل داخلي للشكل المحدد")
    var soft by remember { mutableFloatStateOf(10f) }
    Slide("النعومة", soft, 0f..60f, "${soft.toInt()}") { soft = it }
    Chips {
        Btn("حافة ناعمة", sel.isNotEmpty()) { st.act("shade_set", a().put("soft", soft)) }
        Btn("ظل داخلي بلوني", sel.isNotEmpty()) { st.act("shade_set", a().put("dx", -soft).put("dy", -soft).put("blur", soft / 2).put("color", (st.color and 0x00FFFFFF).toLong() or 0x80000000L)) }
        Btn("شيل", sel.isNotEmpty()) { st.act("shade_set", a()) }
    }

    Head("تنظيف الخطوط")
    var tail by remember { mutableFloatStateOf(30f) }
    Slide("طول الذيل الي ينقص", tail, 4f..120f, "${tail.toInt()}") { tail = it }
    Chips {
        Btn("قص الأطراف الطالعة") { st.run { val r = st.project.call("trim_tails", a().put("max", tail)) as JSONObject; st.message = "انقصت ${r.optInt("count")} خط"; st.touch() } }
        Btn("الخطوط المتقاطعة لشكل ملوّن", sel.size >= 2) { st.act("weld_shape", a().put("fill", st.color.toLong() and 0xFFFFFFFFL), "صار شكل مسدود") }
    }

    Head("فرش فوتوشوب (ABR)", "تنطبع شكل الفرشة على طول الخط المحدد.")
    val ctx = LocalContext.current
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) st.run {
            val bytes = ctx.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
            require(bytes.size <= 20_000_000) { "ملف الفرش أكبر من ٢٠ ميگا" }
            val r = st.project.call("brush_import", obj("data" to android.util.Base64.encodeToString(bytes, android.util.Base64.NO_WRAP))) as JSONObject
            st.message = "انستوردت ${r.optInt("count")} فرشة"; st.touch()
        }
    }
    var size by remember { mutableFloatStateOf(40f) }
    var gap by remember { mutableFloatStateOf(14f) }
    val stamps = more.optJSONArray("stamps") ?: JSONArray()
    Chips { Btn("استورد ملف ABR") { pick.launch(arrayOf("*/*")) } }
    if (stamps.length() > 0) {
        Slide("حجم الفرشة", size, 4f..200f, "${size.toInt()}") { size = it }
        Slide("المسافة", gap, 2f..120f, "${gap.toInt()}") { gap = it }
        Chips { repeat(stamps.length()) { i -> Btn(stamps.getJSONObject(i).optString("name"), sel.isNotEmpty()) { st.act("stamp_apply", a().put("stamp", i).put("size", size).put("spacing", gap)) } } }
    }

    Head("ضغط القلم", "أقل من ١ = خفيف يطلع أثخن، أكبر من ١ = تحتاج تضغط أكثر.")
    Slide("منحني الضغط", st.penGamma, 0.3f..3f, "%.2f".format(st.penGamma)) { st.penGamma = it; st.project.call("set_meta", obj("key" to "pen_gamma", "value" to it.toString())) }
}

// ───────────── إطار بإطار ─────────────
@Composable
private fun ColumnScope.FramesTab(st: WorkState, more: JSONObject, onClose: () -> Unit) {
    val layer = st.layer
    Head("منتقي الرسمات", "اضغط رسمة حتى تنحط بالإطار الحالي.")
    val cells = layer?.cells?.map { it.frame }.orEmpty()
    val thumbs = remember(st.tick, st.layerId) { cells.take(48).map { f -> f to runCatching { thumbOf(st, st.project.drawList(f.toFloat(), st.layerId), 120) }.getOrNull() } }
    Chips {
        thumbs.forEach { (f, b) ->
            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.clickable { st.act("cell_paste", obj("layer" to st.layerId, "from" to f, "frame" to st.frame), "انحطت رسمة الإطار ${f + 1}") }) {
                if (b != null) Image(b.asImageBitmap(), "رسمة ${f + 1}", Modifier.width(84.dp).border(1.dp, Brand.Line))
                Text("${f + 1}", fontSize = 10.sp, color = Brand.Muted)
            }
        }
    }

    Head("تعليم المفتاح بهالإطار")
    Chips {
        Btn("رئيسي") { st.act("key_tag", obj("frame" to st.frame, "tag" to 1)) }
        Btn("بيني (Breakdown)") { st.act("key_tag", obj("frame" to st.frame, "tag" to 2)) }
        Btn("تفصيلي") { st.act("key_tag", obj("frame" to st.frame, "tag" to 3)) }
        Btn("شيل") { st.act("key_tag", obj("frame" to st.frame, "tag" to 0)) }
    }

    Head("تقليل المفاتيح", "يشيل المفاتيح الي ما تغيّر الحركة.")
    var tol by remember { mutableFloatStateOf(1f) }
    Slide("السماحية", tol, 0.2f..8f) { tol = it }
    Chips { Btn("قلّل") { st.run { val r = st.project.call("keys_reduce", obj("tolerance" to tol)) as JSONObject; st.message = "انشال ${r.optInt("count")} مفتاح"; st.touch() } } }

    Head("تحويل ناعم ومطة السرعة (للطبقة الحالية)")
    val morph = more.optJSONArray("morph")?.let { a -> (0 until a.length()).any { a.getLong(it) == st.layerId } } == true
    val smear = more.optJSONObject("smear")?.optDouble(st.layerId.toString(), 0.0)?.toFloat() ?: 0f
    Chips { FilterChip(morph, { st.act("morph_set", obj("layer" to st.layerId, "on" to !morph)) }, { Text("تحويل ناعم بين الرسمتين", fontSize = 12.sp) }) }
    var sm by remember(st.layerId, smear) { mutableFloatStateOf(smear) }
    Slide("مطة الحركة السريعة", sm, 0f..3f) { sm = it }
    Chips { Btn("طبّق المطة") { st.act("smear_set", obj("layer" to st.layerId, "amount" to sm)) } }

    Head("منحني الزمن", "حدد: بالإطار الحالي ينعرض أي إطار. بين النقاط السرعة تتغير.")
    var src by remember { mutableFloatStateOf(st.frame.toFloat()) }
    val keys = more.optJSONArray("remap") ?: JSONArray()
    val last = (st.project.summary.frames - 1).coerceAtLeast(1).toFloat()
    Slide("يعرض الإطار", src, 0f..last, "${src.toInt() + 1}") { src = it }
    fun list() = (0 until keys.length()).map { keys.getJSONArray(it).let { k -> k.getDouble(0).toFloat() to k.getDouble(1).toFloat() } }
    fun save(l: List<Pair<Float, Float>>) = st.act("time_remap", obj("keys" to JSONArray(l.map { JSONArray(listOf(it.first.toDouble(), it.second.toDouble())) })))
    Chips {
        Btn("ضيف نقطة") { save(list().filter { it.first != st.frame.toFloat() } + (st.frame.toFloat() to src.roundToInt().toFloat())) }
        Btn("امسح المنحني", keys.length() > 0) { save(emptyList()) }
    }
    if (keys.length() > 0) Text(list().joinToString("  ") { "${it.first.toInt() + 1}←${it.second.toInt() + 1}" }, fontSize = 11.sp, color = Brand.Muted)

    Head("فيديو مرجع تحت الرسم (للتتبع)")
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) { st.refVideo = uri; st.message = "انفتح الفيديو المرجع"; onClose() } }
    Chips {
        Btn("اختار فيديو") { pick.launch(arrayOf("video/*")) }
        Btn("شيل الفيديو", st.refVideo != null) { st.refVideo = null }
    }
    Slide("وضوح المرجع", st.refAlpha, 0.1f..1f, "${(st.refAlpha * 100).toInt()}٪") { st.refAlpha = it }
}

// ───────────── العظام ─────────────
@Composable
private fun ColumnScope.RigTab(st: WorkState, more: JSONObject) {
    val s = st.project.summary
    val bones = s.bones.map { it.id to it.name }
    val layers = s.layers.map { it.id to it.name }
    val bone = st.selBone ?: 0L
    if (bones.isEmpty()) { Text("ماكو عظام بالمشروع. ضيف عظام من وضع «عظام».", fontSize = 13.sp, color = Brand.Muted) }
    Chips { Pick("العظمة", bones, bone) { st.selBone = it } }
    val last = (s.frames - 1).coerceAtLeast(1).toFloat()
    var to by remember { mutableFloatStateOf((st.frame + 24f).coerceAtMost(last)) }
    Slide("إلى إطار (للمدى)", to, 0f..last, "${to.toInt() + 1}") { to = it }
    val has = bone != 0L

    Head("مفصل ناعم", "اختار عظمة الساعد أو الساق، والطبقة الحالية تتوزع أوزانها بتدرج يم المفصل.")
    var rad by remember { mutableFloatStateOf(50f) }
    Slide("نصف القطر", rad, 10f..200f, "${rad.toInt()}") { rad = it }
    Chips { Btn("نعّم المفصل", has) { st.act("smooth_joint", obj("layer" to st.layerId, "bone" to bone, "radius" to rad)) } }

    Head("عظمة تحرك عظمة", "دوران العظمة المختارة يحرك موقع أو حجم الثانية.")
    var dst by remember { mutableLongStateOf(0L) }
    var prop by remember { mutableIntStateOf(1) }
    var ratio by remember { mutableFloatStateOf(40f) }
    Chips {
        Pick("الثانية", bones, dst) { dst = it }
        listOf("أفقي", "عمودي", "الحجم").forEachIndexed { i, n -> FilterChip(prop == i, { prop = i; ratio = if (i == 2) 0.3f else 40f }, { Text(n, fontSize = 12.sp) }) }
    }
    Slide("النسبة", ratio, if (prop == 2) -2f..2f else -200f..200f, "%.1f".format(ratio)) { ratio = it }
    Chips {
        Btn("اربط", has && dst != 0L) { st.act("driver_set", obj("src" to bone, "dst" to dst, "prop" to prop, "ratio" to ratio)) }
        Btn("فك الربط", has && dst != 0L) { st.act("driver_set", obj("src" to bone, "dst" to dst, "prop" to prop, "ratio" to 0)) }
    }

    Head("حركة قوسية للعظمة", "من الإطار الحالي إلى «إلى إطار».")
    var bulge by remember { mutableFloatStateOf(0.6f) }
    Slide("انحناء القوس", bulge, -2f..2f) { bulge = it }
    Chips { Btn("سوّي قوس", has) { st.act("arc_keys", obj("bone" to bone, "from" to st.frame, "to" to to.toInt(), "bulge" to bulge)) } }

    Head("تغيير أبو العظمة ويا الوقت", "مثلاً كوب ينتقل من إيد لإيد بالإطار الحالي.")
    var parent by remember { mutableLongStateOf(0L) }
    Chips {
        Pick("الأب الجديد", listOf(0L to "الأصلي") + bones.filter { it.first != bone }, parent) { parent = it }
        Btn("بدّل من هالإطار", has) { st.act("parent_key", obj("bone" to bone, "parent" to parent, "frame" to st.frame)) }
        Btn("شيل تبديل الإطار", has) { st.act("parent_key", obj("bone" to bone, "frame" to st.frame, "remove" to true)) }
    }

    Head("اهتزاز الموقع أو الحجم", "للخدود والبطن: تلحق الحركة وتتجاوزها شوية.")
    val bouncing = more.optJSONArray("bounce")?.let { a -> (0 until a.length()).any { a.getJSONObject(it).getLong("bone") == bone } } == true
    var stiff by remember { mutableFloatStateOf(0.3f) }
    Slide("الشدة", stiff, 0.05f..0.8f, "%.2f".format(stiff)) { stiff = it }
    Chips {
        Btn("اهتزاز موقع", has) { st.act("bounce_set", obj("bone" to bone, "stiff" to stiff)) }
        Btn("اهتزاز حجم", has) { st.act("bounce_set", obj("bone" to bone, "stiff" to stiff, "scale" to true)) }
        Btn("شيل", bouncing) { st.act("bounce_set", obj("bone" to bone, "on" to false)) }
    }

    Head("سقوط رخو (Ragdoll)", "العظمة وأبناؤها تنسدل من الإطار الحالي، والمفاتيح تنكتب.")
    Chips { Btn("أسقطها", has) { st.act("ragdoll", obj("bone" to bone, "from" to st.frame, "to" to to.toInt())) } }

    Head("قلب الوقفة يمين ↔ يسار", "يعتمد على أسماء العظام (يمين/يسار).")
    Chips { Btn("اقلب وقفة هالإطار") { st.act("flip_pose", obj("frame" to st.frame)) } }

    Head("لصق طبقتين", "الحواف القريبة تنجذب لبعض (مثل الكتف والذراع).")
    var other by remember { mutableLongStateOf(0L) }
    var glue by remember { mutableFloatStateOf(18f) }
    Chips { Pick("الطبقة الثانية", layers.filter { it.first != st.layerId }, other) { other = it } }
    Slide("مدى اللصق", glue, 4f..80f, "${glue.toInt()}") { glue = it }
    Chips {
        Btn("الصق", other != 0L) { st.act("glue_set", obj("a" to st.layerId, "b" to other, "radius" to glue)) }
        Btn("فك", other != 0L) { st.act("glue_set", obj("a" to st.layerId, "b" to other, "radius" to 0)) }
    }

    Head("أشكال مزج (Blend Shapes)", "احفظ شكل من رسمة الطبقة الحالية (كلها أو المحدد)، وبعدين حركه بالمنزلق.")
    var grow by remember { mutableFloatStateOf(0.4f) }
    var lift by remember { mutableFloatStateOf(0f) }
    var name by remember { mutableStateOf("") }
    OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("اسم الشكل (مثلاً: ابتسامة)") })
    Slide("فتح عمودي", grow, -0.9f..2f, "%.1f".format(grow)) { grow = it }
    Slide("رفع الأطراف", lift, -80f..80f, "${lift.toInt()}") { lift = it }
    val blends = more.optJSONArray("blends") ?: JSONArray()
    Chips { Btn("احفظ الشكل") { st.act("blend_save", obj("layer" to st.layerId, "frame" to st.frame, "ids" to JSONArray(st.selIds), "grow" to grow, "lift" to lift, "name" to name.ifBlank { "شكل ${blends.length() + 1}" })) } }
    repeat(blends.length()) { i ->
        val b = blends.getJSONObject(i)
        var v by remember(i, st.frame, st.tick) {
            val k = b.optJSONArray("keys")
            mutableFloatStateOf(k?.let { a -> (0 until a.length()).map { a.getJSONArray(it) }.lastOrNull { it.getDouble(0) <= st.frame }?.getDouble(1)?.toFloat() } ?: 0f)
        }
        Slide(b.optString("name"), v, 0f..1f, "${(v * 100).toInt()}٪") { v = it }
        Chips {
            Btn("سجّل مفتاح هنا") { st.act("blend_key", obj("index" to i, "frame" to st.frame, "value" to v)) }
            Btn("احذف الشكل") { st.act("blend_remove", obj("index" to i)) }
        }
    }

    Head("حركة عين طبيعية", "اختار عصا العين، والمفاتيح تنكتب من الإطار الحالي.")
    val ctl = st.cachedControllers()
    var eye by remember { mutableLongStateOf(ctl.firstOrNull { it.name.contains("عين") }?.id ?: 0L) }
    var amt by remember { mutableFloatStateOf(0.25f) }
    Chips { Pick("العصا", ctl.map { it.id to it.name }, eye) { eye = it } }
    Slide("مدى النظرة", amt, 0.05f..0.8f, "%.2f".format(amt)) { amt = it }
    Chips { Btn("ولّد حركة العين", eye != 0L) { st.act("saccade", obj("controller" to eye, "from" to st.frame, "to" to to.toInt(), "amount" to amt, "seed" to (System.currentTimeMillis() % 100000))) } }

    Head("مسار طرف العظمة", "يرسم القوس على اللوحة حتى تشوف سلاسة الحركة.")
    Chips { FilterChip(st.motionArc, { st.motionArc = !st.motionArc; st.touch() }, { Text("بيّن قوس العظمة المختارة", fontSize = 12.sp) }) }
}

// ───────────── المؤثرات ─────────────
@Composable
private fun ColumnScope.FxTab(st: WorkState, more: JSONObject) {
    val light = more.optJSONObject("light")
    Head("ضوء على الشخصية وضوء حافة")
    var angle by remember { mutableFloatStateOf(light?.optDouble("angle", -45.0)?.toFloat() ?: -45f) }
    var strength by remember { mutableFloatStateOf(light?.optDouble("strength", 0.4)?.toFloat() ?: 0.4f) }
    var rim by remember { mutableFloatStateOf(light?.optDouble("rim", 0.4)?.toFloat() ?: 0.4f) }
    Slide("اتجاه الضوء", angle, -180f..180f, "${angle.toInt()}°") { angle = it }
    Slide("قوة الظل", strength, 0f..1f, "${(strength * 100).toInt()}٪") { strength = it }
    Slide("ضوء الحافة", rim, 0f..1f, "${(rim * 100).toInt()}٪") { rim = it }
    Chips {
        Btn("شغّل الضوء") { st.act("light_set", obj("angle" to angle, "strength" to strength, "rim" to rim)) }
        Btn("طفّي", light != null) { st.act("light_set", obj("on" to false)) }
    }

    Head("ظل تلامس تحت الطبقة الحالية")
    val contact = more.optJSONArray("contact")?.let { a -> (0 until a.length()).any { a.getLong(it) == st.layerId } } == true
    Chips { FilterChip(contact, { st.act("contact_shadow", obj("layer" to st.layerId, "on" to !contact)) }, { Text("ظل تحت القدم", fontSize = 12.sp) }) }

    Head("ضباب العمق وعمق الميدان", "يشتغلن على الطبقات الي إلها عمق (z) أكبر من صفر.")
    var fog by remember { mutableFloatStateOf(0.5f) }
    var blur by remember { mutableFloatStateOf(8f) }
    var focus by remember { mutableFloatStateOf(0f) }
    Slide("الضباب", fog, 0f..1f, "${(fog * 100).toInt()}٪") { fog = it }
    Chips {
        Btn("ضباب أزرق") { st.act("fog_set", obj("strength" to fog, "color" to 0xFFBFD3E6L)) }
        Btn("ضباب بلوني") { st.act("fog_set", obj("strength" to fog, "color" to (st.color.toLong() and 0xFFFFFFFFL))) }
        Btn("طفّي", more.has("fog") && !more.isNull("fog")) { st.act("fog_set", obj("strength" to 0)) }
    }
    Slide("عمق التركيز", focus, -500f..2000f, "${focus.toInt()}") { focus = it }
    Slide("قوة التغويش", blur, 0f..40f, "${blur.toInt()}") { blur = it }
    Chips {
        Btn("عمق ميدان") { st.act("dof_set", obj("focus" to focus, "blur" to blur)) }
        Btn("طفّي", more.has("dof") && !more.isNull("dof")) { st.act("dof_set", obj("blur" to 0)) }
        Btn("عمق الطبقة +200") { val z = st.layer?.z3d ?: 0f; st.setZ3d(st.layerId, z + 200f); st.message = "عمق الطبقة ${(z + 200).toInt()}" }
        Btn("عمق الطبقة 0") { st.setZ3d(st.layerId, 0f) }
    }

    Head("تموج (ماي، علم، دخان) للطبقة الحالية")
    var amp by remember { mutableFloatStateOf(10f) }
    var len by remember { mutableFloatStateOf(140f) }
    var spd by remember { mutableFloatStateOf(1f) }
    Slide("السعة", amp, 1f..60f, "${amp.toInt()}") { amp = it }
    Slide("طول الموجة", len, 30f..600f, "${len.toInt()}") { len = it }
    Slide("السرعة", spd, 0.1f..4f) { spd = it }
    Chips {
        Btn("شغّل التموج") { st.act("wave_set", obj("layer" to st.layerId, "amp" to amp, "length" to len, "speed" to spd)) }
        Btn("طفّي") { st.act("wave_set", obj("layer" to st.layerId, "amp" to 0)) }
    }

    Head("الكاميرا تلحق الشخصية", "تلحق الطبقة الحالية من الإطار الحالي لآخر المشهد.")
    var smooth by remember { mutableFloatStateOf(0.6f) }
    Slide("النعومة", smooth, 0f..0.95f, "${(smooth * 100).toInt()}٪") { smooth = it }
    Chips { Btn("اكتب حركة الكاميرا") { st.act("camera_follow", obj("layer" to st.layerId, "from" to st.frame, "to" to st.project.summary.frames - 1, "smooth" to smooth)) } }
}

// ───────────── الإنتاج ─────────────
@Composable
private fun ColumnScope.ProductionTab(st: WorkState, more: JSONObject, onClose: () -> Unit) {
    val s = st.project.summary
    Head("أحداث على الخط الزمني", "غبار (خطوة أو سقطة) بالإطار الحالي، وياه صوت إذا تريد.")
    var dust by remember { mutableFloatStateOf(60f) }
    Slide("حجم الغبار", dust, 20f..250f, "${dust.toInt()}") { dust = it }
    val sound = rememberAudioPicker(st)
    Chips {
        Btn("غبار هنا") { st.act("event_add", obj("frame" to st.frame, "size" to dust), "انضاف غبار بالإطار ${st.frame + 1}") }
        Btn("شيل حدث هالإطار") { st.act("event_add", obj("frame" to st.frame, "remove" to true)) }
        Btn("ضيف صوت من هنا") { sound() }
    }

    Head("حالات الشخصية (للألعاب)", "كل حالة مدى إطارات. المعاينة تكرر المدى.")
    val states = more.optJSONArray("states") ?: JSONArray()
    val last = (s.frames - 1).coerceAtLeast(1).toFloat()
    var name by remember { mutableStateOf("") }
    var to by remember { mutableFloatStateOf(last) }
    var loop by remember { mutableStateOf(true) }
    var next by remember { mutableStateOf("") }
    OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("اسم الحالة (وقوف، مشي، قفز)") })
    OutlinedTextField(next, { next = it }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("تروح بعدها لـ (أسماء بفاصلة)") })
    Slide("آخر إطار", to, 0f..last, "${to.toInt() + 1}") { to = it }
    Chips {
        FilterChip(loop, { loop = !loop }, { Text("تتكرر", fontSize = 12.sp) })
        Btn("احفظ من الإطار الحالي", name.isNotBlank()) { st.act("state_set", obj("name" to name.trim(), "from" to st.frame, "to" to maxOf(to.toInt(), st.frame), "looped" to loop, "next" to JSONArray(next.split('،', ',').map { it.trim() }.filter { it.isNotEmpty() }))) }
        Btn("وقّف المعاينة", st.playRange != null) { st.playRange = null; st.playing = false }
    }
    val clip = androidx.compose.ui.platform.LocalClipboardManager.current
    if (states.length() > 0) Chips { Btn("انسخ آلة الحالات JSON (للمبرمج)") { clip.setText(androidx.compose.ui.text.AnnotatedString(JSONObject().put("fps", s.fps).put("states", states).toString(2))); st.message = "انتسخت" } }
    repeat(states.length()) { i ->
        val o = states.getJSONObject(i); val n = o.optString("name")
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("$n · ${o.optInt("from") + 1}–${o.optInt("to") + 1}", Modifier.weight(1f), fontSize = 13.sp)
            TextButton({ st.playRange = intArrayOf(o.optInt("from"), o.optInt("to")); st.frame = o.optInt("from"); st.playing = true; onClose() }) { Text("عاين") }
            ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) { st.act("state_remove", obj("name" to n)) }
        }
    }

    Head("لوحة القصة", "كل لقطة: إطار، مدة، حركة وحوار. «أنيماتيك» يسوي منها فيلم بالمونتاج.")
    val panels = remember(more.optJSONArray("board")?.toString()) {
        val a = more.optJSONArray("board") ?: JSONArray()
        mutableStateListOf<JSONObject>().apply { for (i in 0 until a.length()) add(a.getJSONObject(i)) }
    }
    fun save() = st.act("board_set", obj("panels" to JSONArray(panels.toList())), "انحفظت اللوحة")
    panels.forEachIndexed { i, p ->
        Row(verticalAlignment = Alignment.CenterVertically) {
            val b = remember(p.optInt("frame"), st.tick) { runCatching { thumbOf(st, st.project.drawList(p.optInt("frame").toFloat()), 120) }.getOrNull() }
            if (b != null) Image(b.asImageBitmap(), "لقطة ${i + 1}", Modifier.width(76.dp).clickable { st.frame = p.optInt("frame") })
            Column(Modifier.weight(1f).padding(horizontal = 6.dp)) {
                var action by remember(p) { mutableStateOf(p.optString("action")) }
                var dialog by remember(p) { mutableStateOf(p.optString("dialog")) }
                OutlinedTextField(action, { action = it; p.put("action", it) }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("الحركة") })
                OutlinedTextField(dialog, { dialog = it; p.put("dialog", it) }, Modifier.fillMaxWidth(), singleLine = true, placeholder = { Text("الحوار") })
                var sec by remember(p) { mutableFloatStateOf(p.optDouble("seconds", 2.0).toFloat()) }
                Slide("المدة", sec, 0.5f..15f, "%.1f ث".format(sec)) { sec = it; p.put("seconds", it.toDouble()) }
            }
            ToolButton(Ic.Trash, "حذف اللقطة", tint = Brand.RoosterRed) { panels.removeAt(i); save() }
        }
    }
    val ctx = LocalContext.current
    Chips {
        Btn("ضيف لقطة من هالإطار") { panels.add(JSONObject().put("frame", st.frame).put("seconds", 2.0).put("action", "").put("dialog", "")); save() }
        Btn("احفظ", panels.isNotEmpty()) { save() }
        Btn("أنيماتيك (فيلم)", panels.isNotEmpty()) {
            save()
            st.run { com.risha.studio.film.Animatic.create(ctx, st.project, panels.toList()); st.message = "انسوى الأنيماتيك: افتحه من «المونتاج» بالشاشة الرئيسية" }
        }
    }

    Head("طابور التصدير", "تصدر أكثر من صيغة ورا بعض.")
    val queue = remember { mutableStateListOf<com.risha.studio.export.Format>() }
    val wanted = listOf(com.risha.studio.export.Format.Mp4, com.risha.studio.export.Format.Gif, com.risha.studio.export.Format.Apng, com.risha.studio.export.Format.PngSeq, com.risha.studio.export.Format.Sprite, com.risha.studio.export.Format.Gltf)
    Chips { wanted.forEach { f -> FilterChip(f in queue, { if (f in queue) queue.remove(f) else queue.add(f) }, { Text(f.ext.uppercase() + if (f == com.risha.studio.export.Format.PngSeq) " (صور)" else if (f == com.risha.studio.export.Format.Sprite) " (ورقة)" else "", fontSize = 12.sp) }) } }
    Chips { Btn("صدّر الطابور (${queue.size})", queue.isNotEmpty() && !com.risha.studio.export.ExportJobs.running) { com.risha.studio.export.ExportJobs.startQueue(ctx, st.project, queue.toList(), st.frame); st.message = "بدا التصدير بالخلفية" } }
    if (com.risha.studio.export.ExportJobs.running) Text("التصدير: ${(com.risha.studio.export.ExportJobs.progress * 100).toInt()}٪", fontSize = 12.sp, color = Brand.Muted)

    Head("شخصية عشوائية", "تنرسم طبقات جديدة: راس وعيون وفم وجسم وأذرع وأرجل.")
    Chips { Btn("ولّد شخصية") { st.act("random_character", obj("seed" to (System.currentTimeMillis() % 1_000_000)), "انرسمت شخصية جديدة") } }
}

// ───────────── التنظيم ─────────────
@Composable
private fun ColumnScope.OrganizeTab(st: WorkState, more: JSONObject, onClose: () -> Unit) {
    val s = st.project.summary
    Head("أدلة على اللوحة")
    Chips { listOf("بدون", "الأثلاث", "المنطقة الآمنة", "الاثنين").forEachIndexed { i, n -> FilterChip(st.guides == i, { st.guides = i; st.touch() }, { Text(n, fontSize = 12.sp) }) } }

    Head("قفل الخط الزمني", "وهو مقفول ما ينضاف ولا ينمسح أي مفتاح بالغلط.")
    val locked = more.optBoolean("locked_time")
    Chips { FilterChip(locked, { st.act("time_lock", obj("on" to !locked)) }, { Text(if (locked) "مقفول 🔒" else "مفتوح", fontSize = 12.sp) }) }

    Head("ملاحظات")
    val notes = more.optJSONObject("notes") ?: JSONObject()
    var scene by remember { mutableStateOf(notes.optString("0")) }
    var layerNote by remember(st.layerId) { mutableStateOf(notes.optString(st.layerId.toString())) }
    OutlinedTextField(scene, { scene = it }, Modifier.fillMaxWidth(), placeholder = { Text("ملاحظة المشهد") })
    OutlinedTextField(layerNote, { layerNote = it }, Modifier.fillMaxWidth(), placeholder = { Text("ملاحظة الطبقة «${st.layer?.name.orEmpty()}»") })
    Chips { Btn("احفظ الملاحظات") { st.act("layer_note", obj("layer" to 0, "text" to scene)); st.act("layer_note", obj("layer" to st.layerId, "text" to layerNote), "انحفظت") } }

    Head("لون الطبقة الحالية", "يبين بقائمة الطبقات.")
    Chips {
        listOf(0xFFF43D4E, 0xFFFF9F1C, 0xFFFFC93C, 0xFF2FA35A, 0xFF2EA8E6, 0xFF7E57C2).forEach { c ->
            Box(Modifier.size(30.dp).background(Color(c), RoundedCornerShape(8.dp)).clickable { st.act("layer_color", obj("layer" to st.layerId, "color" to c)) })
        }
        Btn("بدون") { st.act("layer_color", obj("layer" to st.layerId, "color" to 0)) }
    }

    Head("صورة مرجع عائمة", "شباك صغير فوق اللوحة تسحبه وين ما تريد، وما ينحسب من الرسمة.")
    val ctx = LocalContext.current
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) st.run {
            val o = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
            ctx.contentResolver.openInputStream(uri)!!.use { android.graphics.BitmapFactory.decodeStream(it, null, o) }
            val d = android.graphics.BitmapFactory.Options().apply { inSampleSize = maxOf(1, maxOf(o.outWidth, o.outHeight) / 1400) }
            st.floatRef = ctx.contentResolver.openInputStream(uri)!!.use { android.graphics.BitmapFactory.decodeStream(it, null, d) } ?: error("ما انقرت الصورة")
            onClose()
        }
    }
    Chips { Btn("افتح صورة") { pick.launch(arrayOf("image/*")) }; Btn("سد الشباك", st.floatRef != null) { st.floatRef = null } }

    Head("اختصارات لوحة المفاتيح", "اضغط الأمر وبعدين اضغط الزر الي تريده على الكيبورد.")
    ShortcutList(ctx)
}

/** صورة المرجع العائمة: تنسحب وتتكبر. */
@Composable
fun FloatingRef(bmp: Bitmap, modifier: Modifier, onClose: () -> Unit) {
    var x by remember { mutableFloatStateOf(24f) }
    var y by remember { mutableFloatStateOf(24f) }
    var w by remember { mutableFloatStateOf(180f) }
    Column(modifier.offset { androidx.compose.ui.unit.IntOffset(x.roundToInt(), y.roundToInt()) }.width(w.dp).background(Brand.Card, RoundedCornerShape(12.dp)).padding(4.dp)) {
        Row(Modifier.fillMaxWidth().pointerInput(Unit) { detectDragGestures { c, d -> c.consume(); x += d.x; y += d.y } }, verticalAlignment = Alignment.CenterVertically) {
            Text("مرجع ⠿", Modifier.weight(1f), fontSize = 11.sp, color = Brand.DeepPurple)
            Text("−", Modifier.clickable { w = (w - 40f).coerceAtLeast(100f) }.padding(horizontal = 8.dp), fontSize = 18.sp)
            Text("+", Modifier.clickable { w = (w + 40f).coerceAtMost(460f) }.padding(horizontal = 8.dp), fontSize = 18.sp)
            ToolButton(Ic.Close, "سد المرجع", onClick = onClose)
        }
        Image(bmp.asImageBitmap(), "صورة مرجع", Modifier.fillMaxWidth().heightIn(max = 520.dp))
    }
}
