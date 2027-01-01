package com.risha.studio.workspace

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.runtime.*
import com.risha.studio.engine.EngineError
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

enum class Mode(val label: String) { Draw("رسم"), Rig("عظام"), Animate("تحريك") }
enum class Tool(val label: String) { Brush("فرشاة"), Eraser("ممحاة"), Fill("تعبئة لاسو"), Line("خط"), Rect("مستطيل"), Ellipse("بيضوي"), Select("تحديد"), Picker("قطّارة"),
    Bucket("تعبئة ذكية"), Text("كتابة"), Smooth("كيّ الخط"), Magnet("مغناطيس"), Thicken("تثخين"), Thin("ترقيق"), Cut("قص الخط"), Smudge("إصبع"), Hook("خطاف"), Pen("قلم المنحنيات"), HideEdge("إخفاء حافة") }
enum class BrushKind(val id: String, val label: String) {
    Pen("pen", "قلم"), Ink("ink", "حبر"), Pencil("pencil", "رصاص"), Marker("marker", "ماركر"),
    Chalk("chalk", "طباشير"), Charcoal("charcoal", "فحم"), Watercolor("watercolor", "مائي"), Spray("spray", "بخاخ"), Crayon("crayon", "شمع")
}
enum class RigTool(val label: String) { Add("إضافة عظمة"), Pose("تحريك العظمة") }
enum class PoseMode(val id: String, val label: String) { Rotate("rotate", "دوران"), Ik("ik", "IK"), Move("move", "تحريك") }

/** حالة مساحة العمل. كل التعديلات تمر بأوامر النواة (تراجع/إعادة). */
class WorkState(val project: Project) {
    var view by mutableStateOf(View())
    /** العرض الرمادي (فحص الضوء والظل) — للعرض بس، الرسمة ما تتغير. */
    var grayView by mutableStateOf(false)
    /** يقلب العرض فوق ↔ جوه (نفس المقاس، الراس يصير جوه). العرض بس، الرسمة ما تتغير. */
    fun toggleFlipViewV() {
        val h = project.summary.height.toFloat()
        view = if (view.flippedV) view.copy(flipH = 0f) else view.copy(flipH = h)
    }
    /** يقلب العرض يمين ↔ يسار (فحص المراية). */
    fun toggleFlipView() {
        val w = project.summary.width.toFloat()
        // نقلب حول وسط الشاشة الحالي حتى الرسمة تبقى بمكانها
        view = if (view.flipped) view.copy(flipW = 0f) else view.copy(flipW = w)
    }
    var frame by mutableIntStateOf(0)
    var mode by mutableStateOf(Mode.Draw)
    /** ضاف حركة جاهزة بهالجلسة: الي بعدها تكمل وراها تلقائياً. */
    var motionAdded = false
    var tool by mutableStateOf(Tool.Brush)
    var brush by mutableStateOf(BrushKind.Pen)
    /** فرشاة من المكتبة (null = الفرش الأساسية). */
    var brushPreset by mutableStateOf<BrushPreset?>(null)
    val recentColors = mutableStateListOf<Int>()
    var brushLibrary by mutableStateOf(false)
    fun rememberColor() {
        recentColors.remove(color); recentColors.add(0, color)
        while (recentColors.size > 16) recentColors.removeAt(recentColors.size - 1)
    }
    fun usePreset(b: BrushPreset?) {
        brushPreset = b
        if (b != null) { brush = b.base; size = b.size; opacity = b.opacity; stabilizer = b.stabilizer }
    }
    var color by mutableIntStateOf(0xFF2B2333.toInt())
    var size by mutableFloatStateOf(8f)
    var opacity by mutableFloatStateOf(1f)
    var stabilizer by mutableFloatStateOf(0.35f)
    /** أكبر فتحة تنسد بالتعبئة الذكية (بكسل). */
    var fillGap by mutableFloatStateOf(8f)
    /** التعبئة تشوف خطوط كل الطبقات الظاهرة (الخطوط بطبقة والتلوين بطبقة ثانية). */
    var fillRefAll by mutableStateOf(false)
    /** أداة القص: تمسح الجزء الزايد بين التقاطعات بدل ما تقص بنقطة. */
    var trimMode by mutableStateOf(false)
    /** الرسم المتناظر: 0 بدون، 1 عمودي، 2 أفقي، 3 الاثنين، 4+ دوراني بعدد النسخ. */
    /** فرشاة صلابة الشبكة: السحب على اللوحة يصلّب نقاط شبكة طبقة الصورة المختارة. */
    var meshRigid by mutableStateOf(false)
    /** تعديل شبكة الثني: سحب نقاطها باللوحة يسجّل مفتاح بالإطار. */
    var latticeEdit by mutableStateOf(false)
    var symmetry by mutableStateOf(0)
    /** الخط الذكي: الخط/الدائرة/المربع المرسوم باليد ينعدل تلقائياً. */
    var smartStroke by mutableStateOf(false)
    var spacingOpen by mutableStateOf(false)
    var macroOpen by mutableStateOf(false)
    var speakOpen by mutableStateOf(false)
    /** نافذة المخرج: القسم المفتوح. */
    var stage by mutableStateOf<Stage?>(null)
    /** صورة رسمة من الورقة تصير شخصية. */
    var drawingOpen by mutableStateOf(false)
    /** لفّة 360 من رسمة أمام وجنب. */
    var turnOpen by mutableStateOf(false)
    /** مصلّح المفاصل. */
    var jointsOpen by mutableStateOf(false)
    /** مخزن الشخصيات. */
    var castOpen by mutableStateOf(false)
    var faceOpen by mutableStateOf(false)
    /** الأداء الحي: "cam" بالكاميرا، "mic" بالصوت. */
    var perform by mutableStateOf<String?>(null)
    /** النقل الحي: مسرح بنسخ من الشخصية يمشون ويا عظامها. */
    var liveStage by mutableStateOf(false)
    /** الكلام المكتوب يبقى حتى لو انسدت النافذة. */
    var speakText by mutableStateOf("")
    var ref3dOpen by mutableStateOf(false)
    /** أداة «ميزات ريشة» الشغالة على اللوحة (null = الأدوات العادية). */
    var lab by mutableStateOf<Lab?>(null)
    /** لوحة يطلبها البحث عن الأوامر. */
    var askPanel by mutableStateOf<String?>(null)
    var labSel by mutableStateOf<Set<Int>>(emptySet())
    var labLoops: List<JSONArray> = emptyList()
    var labSize by mutableFloatStateOf(60f)
    /** السحب الحي يسجّل على الخط الزمني. */
    var labRecord by mutableStateOf(false)
    /** طبقات مختارة سوه (للّفّة المجسمة والأجسام). */
    var labPicked by mutableStateOf<Set<Long>>(emptySet())
    var labBodies by mutableStateOf<Map<Long, LabBody>>(emptyMap())
    var labGravity by mutableFloatStateOf(1f)
    var labWalls by mutableStateOf(true)
    /** وضع البث: اللوحة وحدها على الشاشة، ولون الخلفية (0 = خلفية المشروع). */
    var clean by mutableStateOf(false)
    /** الحركة الحرة: شاشة الشخصية وحدها بثلاث عصي. */
    var freeMotion by mutableStateOf(false)
    /** قسم «تحريك وإنتاج»، وعظام الشخصية المختارة بيه (null = الكل). */
    var production by mutableStateOf(false)
    var boneFilter by mutableStateOf<Set<Long>?>(null)
    var askExport by mutableStateOf(false)
    val freeKnobs = androidx.compose.runtime.mutableStateListOf(androidx.compose.ui.geometry.Offset.Zero, androidx.compose.ui.geometry.Offset.Zero, androidx.compose.ui.geometry.Offset.Zero)
    val freeHidden = androidx.compose.runtime.mutableStateListOf(false, false, false)
    var cleanBg by mutableIntStateOf(0)
    /** ألوان قشر البصل: قبل وبعد. */
    var onionPast by mutableIntStateOf(0xFFF43D4E.toInt())
    var onionNext by mutableIntStateOf(0xFF2EA8E6.toInt())
    var searchOpen by mutableStateOf(false)
    /** زر القائمة الدائرية فوق اللوحة. */
    var pieOn by mutableStateOf(true)
    /** نقاط أداة القلم بالمنحنيات (بإحداثيات المشهد). */
    val penPts = androidx.compose.runtime.mutableStateListOf<Pair<Float, Float>>()
    /** المسطرة المنحنية (نقاط x,y) ونرسمها بالخط الجاي إذا rulerCapture. */
    var curveRuler by mutableStateOf<FloatArray?>(null)
    var rulerCapture by mutableStateOf(false)
    var penFill by mutableStateOf(false)
    /** المرجع ثلاثي الأبعاد الظاهر فوق اللوحة (null = مخفي). */
    var ref3d by mutableStateOf<Ref3D?>(null)
    /** خطوات الماكرو الجاري تسجيله (null = ماكو تسجيل). */
    var macroSteps by mutableStateOf<JSONArray?>(null)
    var macroBase: Pair<Long, Int> = 0L to 0
    /** الرسم على كذا إطار مرة وحدة (1 = الإطار الحالي بس). */
    var multiFrames by mutableStateOf(1)
    /** مساطر الرسم: 0 بدون، 1 متوازي (زاوية + عمودها)، 2 منظور نقطة وحدة، 3 منظور نقطتين. */
    var ruler by mutableStateOf(0)
    var rulerAngle by mutableFloatStateOf(0f)
    /** خط الأفق (نسبة من الارتفاع) ونقاط التلاشي (نسبة من العرض). */
    var horizon by mutableFloatStateOf(0.45f)
    var vp1x by mutableFloatStateOf(0.5f)
    var vp2x by mutableFloatStateOf(1.4f)
    /** قشر البصل المتقدم: كم إطار قبل وبعد، وبس الرسمات المفتاحية. */
    var onionBefore by mutableStateOf(1)
    var onionAfter by mutableStateOf(1)
    var onionKeysOnly by mutableStateOf(false)
    /** التتبّع بالإزاحة: إزاحة ودوران رسمة البصل السابقة حتى ترسم فوقها بمكان جديد. */
    var traceDx by mutableStateOf(0f)
    var traceDy by mutableStateOf(0f)
    var traceRot by mutableStateOf(0f)
    /** مكان الكتابة المنتظر (يفتح نافذة النص). */
    var textAt by mutableStateOf<Pair<Float, Float>?>(null)
    /** قوة أدوات تعديل الخط. */
    var sculptStrength by mutableFloatStateOf(0.5f)
    var layerId by mutableLongStateOf(project.summary.layers.lastOrNull { it.kind == "draw" }?.id ?: project.summary.layers.lastOrNull()?.id ?: 0L)
    var onion by mutableStateOf(false)
    private var playState by mutableStateOf(false)
    private var held by mutableIntStateOf(0)
    var playing: Boolean
        get() = playState
        set(v) { if (v && !playState) held = frame; playState = v }
    /** الإطار الي تعتمد عليه اللوحات والأزرار: واگف وقت التشغيل، فالقوائم ما تنبني من جديد ٢٤ مرة بالثانية. */
    val panelFrame: Int get() = if (playState) held else frame
    var audioRev by mutableStateOf(0)
    var palmReject by mutableStateOf(false)
    var allowRotate by mutableStateOf(true)
    var tapGestures by mutableStateOf(true)
    var rigTool by mutableStateOf(RigTool.Add)
    var poseMode by mutableStateOf(PoseMode.Rotate)
    var selBone by mutableStateOf<Long?>(null)
    var selIds by mutableStateOf<List<Long>>(emptyList())
    var selBox by mutableStateOf<FloatArray?>(null)
    var dragDx by mutableFloatStateOf(0f)
    var dragDy by mutableFloatStateOf(0f)
    var preview by mutableStateOf<PreviewStroke?>(null)
    var message by mutableStateOf<String?>(null)
    // استوديو العظام والعصي
    var showControllers by mutableStateOf(true)
    /** لوحة عصي العظام اليسرى (ثلاث أقسام). */
    var boneSticks by mutableStateOf(true)
    // خيارات العرض (الشريط الثالث)
    var showGrid by mutableStateOf(false)
    var showBones by mutableStateOf(true)
    /** التحكم بالعظام على شكل دوائر بدل شكل العظمة (اختيار المستخدم). */
    var boneCircles by mutableStateOf(false)
    /** لوحة «أدوات الاستوديو» من مساحة العمل. */
    var studioTools by mutableStateOf(false)
    var cleanToolsOpen by mutableStateOf(false)
    var advancedOpen by mutableStateOf(false)
    /** الخط المستقيم ينجذب كل 45 درجة. */
    var line45 by mutableStateOf(false)
    /** الممحاة تمسح الخطوط المحددة بس. */
    var eraseSelected by mutableStateOf(false)
    /** خطوط فواصل بالخط الزمني كل 2 أو 3 إطارات (0 = بدون). */
    var guideStep by mutableIntStateOf(0)
    var movingLayersOnly by mutableStateOf(false)
    /** لوحة حالة العظام بمساحة الرسم الرئيسية. */
    var boneStatus by mutableStateOf(false)
    /** الطاولة الضوئية: باقي الطبقات باهتة والطبقة الي ترسم بيها واضحة. */
    var lightTable by mutableStateOf(false)
    /** العظام الداخلية (أصابع، مساعدات) مخفية، وهذا الزر يطلعها كلها. */
    var allBones by mutableStateOf(false)
    /** ألوان العظام حسب العضو: يمين، يسار، رجلين، راس، جذع، ذيل. */
    var limbColors by mutableStateOf(false)
    var eyeBones: Set<Long> = emptySet(); private set
    var shownBones: LongArray = LongArray(0); private set
    var showPaths by mutableStateOf(false)
    var moreOpen by mutableStateOf(false)
    var moreTab = 0
    /** منحني ضغط القلم. */
    var penGamma by mutableFloatStateOf(1f)
    var refVideo by mutableStateOf<android.net.Uri?>(null)
    var refAlpha by mutableFloatStateOf(0.45f)
    /** معاينة حالة: التشغيل يكرر هالمدى بس. */
    var playRange by mutableStateOf<IntArray?>(null)
    var motionArc by mutableStateOf(false)
    /** 0 بدون، 1 الأثلاث، 2 المنطقة الآمنة، 3 الاثنين. */
    var guides by mutableStateOf(0)
    var floatRef by mutableStateOf<android.graphics.Bitmap?>(null)
    var sidePanel by mutableStateOf(true)
    var ctlEdit by mutableStateOf(false)
    var selController by mutableStateOf<Long?>(null)
    /** تقرير بناء تلقائي ينتظر الاعتماد (المعاملة مفتوحة بالنواة). */
    var pendingBuild by mutableStateOf<String?>(null)
    var viewInit = false
    private var localTick by mutableIntStateOf(0)
    val tick get() = project.revision + localTick * 100003

    // ذاكرة قوائم الرسم: التكبير والتحريك والبصل ما يعيدون حساب الرسمة من المحرك إلا إذا تغيّر المشروع
    // كل إطارات اللوب تبقى محفوظة (حسب ذاكرة الجهاز): التشغيل من ثاني دورة ما يحتاج المحرك أصلاً
    private val drawCache = LinkedHashMap<Int, FloatArray>(64, 0.75f, true)
    private var drawCacheTick = Long.MIN_VALUE
    private var drawCacheSize = 0
    /** مفتاح ذاكرة الرسم: يتغير ويا كل تعديل، مو ويا redraw(). */
    val drawKey: Long get() = tick.toLong() * 7919 + liveTick
    fun cachedDrawList(frame: Int): FloatArray {
        val t = drawKey
        if (t != drawCacheTick) { drawCache.clear(); drawCacheSize = 0; drawCacheTick = t }
        drawCache[frame]?.let { return it }
        val l = project.drawList(frame.toFloat()).also { scene.weigh(it.size) }
        drawCacheSize += l.size
        val it = drawCache.values.iterator()
        while (drawCacheSize > com.risha.studio.engine.Mem.listFloats && it.hasNext()) { drawCacheSize -= it.next().size; it.remove() }
        drawCache[frame] = l
        return l
    }
    /** رسم المشاهد الثقيلة بخيط ثاني (الشاشة ما تتجمد). */
    val scene = SceneRenderer(this)
    /** آخر خط انرسم، يبقى ظاهر لحد ما توصل الرسمة الجديدة من الخيط الثاني. */
    var ghost: PreviewStroke? = null

    /** كاميرا المشهد بهالإطار كمصفوفة: المشهد ← الورقة. العظام والتحديد واللمس لازم يمرون منها. */
    private var camKey = -1L to -1; private var camM = android.graphics.Matrix(); private var camInv = android.graphics.Matrix(); private var camZ = 1f
    fun camera(frame: Int): android.graphics.Matrix {
        val k = (tick.toLong() * 7919 + liveTick) to frame
        if (k != camKey) {
            camKey = k
            val a = runCatching { project.query("camera_matrix", org.json.JSONObject().put("frame", frame)) as org.json.JSONArray }.getOrNull()
            camM = android.graphics.Matrix(); camZ = 1f
            if (a != null && a.length() == 6) {
                val v = FloatArray(6) { a.getDouble(it).toFloat() }
                camM.setValues(floatArrayOf(v[2] - v[0], v[4] - v[0], v[0], v[3] - v[1], v[5] - v[1], v[1], 0f, 0f, 1f))
                camZ = kotlin.math.hypot(v[2] - v[0], v[3] - v[1]).coerceAtLeast(0.05f)
            }
            camInv = android.graphics.Matrix().also { if (!camM.invert(it)) it.reset() }
        }
        return camM
    }
    /** تكبير الكاميرا بالإطار الحالي (حتى سمك خطوط العظام ومساحة اللمس تبقى ثابتة على الشاشة). */
    val cameraZoom: Float get() { camera(frame); return camZ }
    /** نقطة على الورقة ← نقطة بالمشهد (عكس الكاميرا). */
    fun toScene(x: Float, y: Float): Pair<Float, Float> { camera(frame); val p = floatArrayOf(x, y); camInv.mapPoints(p); return p[0] to p[1] }

    private var boneCache = FloatArray(0); private var boneKey = -1L to -1; private var boneShow: Pair<Boolean, Pair<Triple<Long?, Set<Long>?, Boolean>, Boolean>> = false to (Triple<Long?, Set<Long>?, Boolean>(null, null, false) to false)
    /** أماكن العظام بهالإطار (تنحسب مرة وحدة لكل تغيير، مو لكل رسمة شاشة). */
    fun cachedBones(frame: Int): FloatArray {
        val k = (tick.toLong() * 7919 + liveTick) to frame
        val show = (allBones || mode == Mode.Rig) to (Triple(selBone, boneFilter, allBones) to limbColors)
        if (k != boneKey || show != boneShow) { boneCache = onlyShown(project.bones(frame.toFloat()), frame, show.first); boneKey = k; boneShow = show }
        return boneCache
    }
    /** يشيل من تراكب العظام الي ما لازم تبين: الداخلية، وعظام الاتجاه المخفي. */
    private fun onlyShown(all: FloatArray, frame: Int, everything: Boolean): FloatArray {
        val v = runCatching { project.query("bone_view", org.json.JSONObject().put("frame", frame)) as org.json.JSONObject }.getOrNull() ?: return all
        fun ids(k: String) = v.getJSONArray(k).let { a -> List(a.length()) { a.getLong(it) } }
        val keep = ids(if (everything) "live" else "control").toHashSet()
        selBone?.let { keep += it }
        boneFilter?.let { keep.retainAll(it) }
        eyeBones = ids("eyes").toSet()
        val out = FloatArray(all.size); var n = 0; val got = ArrayList<Long>()
        for (k in 0 until (if (all.isEmpty()) 0 else all[0].toInt())) {
            val o = 1 + k * 8; val id = all[o].toLong()
            if (id in keep) { all.copyInto(out, 1 + n * 8, o, o + 8); n++; got += id }
        }
        shownBones = got.toLongArray()
        if (limbColors) {
            val of = limbGroups()
            for (i in 0 until n) { val o = 1 + i * 8; val c = LIMB_COLORS[of[out[o].toLong()] ?: 0]; out[o + 5] = (c ushr 16).toFloat(); out[o + 6] = (c and 0xFFFF).toFloat() }
        }
        out[0] = n.toFloat()
        return out.copyOf(1 + n * 8)
    }

    /** أعضاء العظام تعتمد على الهيكل بس، فما تنحسب من جديد مع كل حركة إصبع. */
    private var groupCache = HashMap<Long, Int>(); private var groupKey = -1
    private fun limbGroups(): Map<Long, Int> {
        if (groupKey != project.revision) {
            val g = runCatching { project.query("bone_groups", org.json.JSONObject()) as org.json.JSONArray }.getOrNull()
            groupCache = HashMap(); if (g != null) for (i in 0 until g.length()) g.getJSONArray(i).let { groupCache[it.getLong(0)] = it.getInt(1) }
            groupKey = project.revision
        }
        return groupCache
    }

    private var ctlCache: List<Ctl> = emptyList(); private var ctlKey = -1 to -1
    fun cachedControllers(): List<Ctl> {
        val k = tick to frame
        if (k != ctlKey) { ctlCache = runCatching { controllerList() }.getOrDefault(emptyList()); ctlKey = k }
        return ctlCache
    }
    fun touch() { localTick++ }
    /** يعيد رسم اللوحة بس (سحب تحديد): بلا ما يمسح ذاكرة الرسم ولا يعيد بناء اللوحات. */
    var uiTick by mutableIntStateOf(0)
        private set
    fun redraw() { uiTick++ }
    /** تحديث حي أثناء السحب (عظمة، عصا، شبكة): يعيد رسم اللوحة بس، مو كل الواجهة.
     *  الواجهة (الخط الزمني، الطبقات...) تتحدث مرة وحدة بالإفلات. هذا الي يخلي السحب سلس. */
    var liveTick by mutableIntStateOf(0)
    fun live() { liveTick++ }

    val layer get() = project.summary.layers.firstOrNull { it.id == layerId }

    fun fit(w: Float, h: Float) {
        val s = project.summary
        val sc = minOf((w - 32f) / s.width, (h - 32f) / s.height).coerceAtLeast(0.02f)
        view = View((w - s.width * sc) / 2f, (h - s.height * sc) / 2f, sc, 0f)
    }

    /** ينفّذ أمراً ويعرض الخطأ للمستخدم بدل الانهيار. */
    fun run(block: () -> Unit): Boolean = try { block(); true } catch (e: EngineError) { message = e.message; false } catch (e: Exception) { message = e.message ?: e.toString(); false }

    fun clearSelection() { selIds = emptyList(); selBox = null; dragDx = 0f; dragDy = 0f }

    fun refreshBox() {
        if (selIds.isEmpty()) { selBox = null; return }
        val r = project.query("bbox", obj("frame" to frame.toFloat(), "layer" to layerId, "ids" to JSONArray(selIds)))
        selBox = (r as? JSONArray)?.let { a -> FloatArray(4) { a.getDouble(it).toFloat() } }
        if (selBox == null) selIds = emptyList()
    }

    fun transformSelection(m: FloatArray) = run {
        if (selIds.isEmpty()) return@run
        project.exec(cmd("transform_strokes", "layer" to layerId, "ids" to JSONArray(selIds), "m" to JSONArray(m.toList())))
        refreshBox()
    }

    fun rotateSelection(deg: Float) {
        val b = selBox ?: return
        val cx = (b[0] + b[2]) / 2; val cy = (b[1] + b[3]) / 2
        val t = (deg * PI / 180).toFloat(); val a = cos(t); val bb = sin(t)
        transformSelection(floatArrayOf(a, bb, -bb, a, cx - a * cx + bb * cy, cy - bb * cx - a * cy))
    }

    fun scaleSelection(k: Float) {
        val b = selBox ?: return
        val cx = (b[0] + b[2]) / 2; val cy = (b[1] + b[3]) / 2
        transformSelection(floatArrayOf(k, 0f, 0f, k, cx - k * cx, cy - k * cy))
    }

    fun flipSelection() {
        val b = selBox ?: return
        val cx = (b[0] + b[2]) / 2
        transformSelection(floatArrayOf(-1f, 0f, 0f, 1f, 2 * cx, 0f))
    }

    /** قلب عمودي (فوق ↔ جوه) حول مركز التحديد. يغير الرسمة فعلاً، ويرجع بالتراجع. */
    fun flipSelectionV() {
        val b = selBox ?: return
        val cy = (b[1] + b[3]) / 2
        transformSelection(floatArrayOf(1f, 0f, 0f, -1f, 0f, 2 * cy))
    }

    /** يقلب كل رسم الطبقة الحالية بهذا الإطار (أفقي أو عمودي) حول مركزه. */
    fun flipLayer(vertical: Boolean) = run {
        val w = project.summary.width.toFloat(); val h = project.summary.height.toFloat()
        val all = project.query("lasso", obj("frame" to frame.toFloat(), "layer" to layerId,
            "poly" to JSONArray(listOf(JSONArray(listOf(-1e5, -1e5)), JSONArray(listOf(w + 1e5, -1e5)), JSONArray(listOf(w + 1e5, h + 1e5)), JSONArray(listOf(-1e5, h + 1e5)))))) as JSONArray
        val ids = (0 until all.length()).map { all.getLong(it) }
        if (ids.isEmpty()) { message = "ماكو رسم بهالطبقة بهالإطار"; return@run }
        selIds = ids; refreshBox()
        if (vertical) flipSelectionV() else flipSelection()
        clearSelection()
        message = if (vertical) "انقلبت الطبقة فوق ↔ جوه" else "انقلبت الطبقة يمين ↔ يسار"
    }

    /** العمليات على الأشكال المحددة: union / subtract / intersect / exclude. */
    fun booleanSelection(op: String) = run {
        if (selIds.size < 2) throw EngineError("حدد شكلين أو أكثر (الأول هو الأساس)")
        val n = project.call("shape_boolean", obj("layer" to layerId, "frame" to frame, "ids" to JSONArray(selIds), "op" to op))
        clearSelection(); message = "صار $n شكل"
    }
    fun outlineSelection() = run {
        val n = project.call("outline_stroke", obj("layer" to layerId, "frame" to frame, "ids" to JSONArray(selIds)))
        clearSelection(); message = "تحوّل $n خط لشكل مملوء"
    }
    fun moveSelectionTo(target: Long) = run {
        val n = project.call("move_strokes_to_layer", obj("layer" to layerId, "to" to target, "frame" to frame, "ids" to JSONArray(selIds)))
        clearSelection(); layerId = target; message = "انتقل $n خط للطبقة"
    }

    fun deleteSelection() = run {
        if (selIds.isEmpty()) return@run
        project.exec(cmd("remove_strokes", "layer" to layerId, "ids" to JSONArray(selIds)))
        clearSelection()
    }

    fun recolorSelection() = run {
        if (selIds.isEmpty()) return@run
        val arr = project.query("strokes", obj("layer" to layerId, "ids" to JSONArray(selIds))) as JSONArray
        for (i in 0 until arr.length()) {
            val s = arr.getJSONObject(i)
            s.put("color", color.toLong() and 0xFFFFFFFFL)
            if (!s.isNull("fill")) s.put("fill", color.toLong() and 0xFFFFFFFFL)
        }
        project.exec(cmd("set_strokes", "layer" to layerId, "strokes" to arr))
    }

    /** لون البكسل المعروض عند نقطة (القطّارة): نرسم نفس قائمة الرسم على بكسل واحد. */
    fun sample(x: Float, y: Float): Int {
        val b = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
        val c = Canvas(b)
        c.drawColor(project.summary.background)
        c.translate(-x, -y)
        Renderer().draw(c, project.drawList(frame.toFloat()), project::bitmap)
        val px = b.getPixel(0, 0); b.recycle()
        return px or (0xFF shl 24)
    }

    // ───── الطبقات ─────
    fun addLayer() = run {
        val r = project.exec(cmd("add_layer", "name" to "طبقة ${project.summary.layers.size + 1}")) as? JSONObject
        r?.optLong("id")?.takeIf { it > 0 }?.let { layerId = it }
            ?: run { layerId = project.summary.layers.lastOrNull()?.id ?: layerId }
    }

    /** أكثر من أب بأوزان (فاضي = يلغي). */
    fun setParents(layer: Long, parents: List<Pair<Long, Float>>) = run {
        project.call("set_parents", obj("layer" to layer, "parents" to JSONArray(parents.map { JSONArray().put(it.first).put(it.second.toDouble()) })))
        message = if (parents.isEmpty()) "انلغى الربط بأكثر من أب" else "الطبقة هسه تتبع ${parents.size} عظام بأوزانها"
    }
    /** العمق ثلاثي الأبعاد للطبقة. */
    fun setZ3d(layer: Long, z: Float) = run { project.call("set_z3d", obj("layer" to layer, "z" to z)) }

    /** دمج الطبقة ويا الي تحتها. */
    fun mergeDown(id: Long) = run {
        val below = project.call("merge_down", obj("layer" to id))
        (below as? Number)?.toLong()?.let { layerId = it }
        message = "اندمجت ويا الطبقة الي تحتها"
    }
    /** تفريغ رسمة الإطار الحالي أو كل الرسمات. */
    fun clearLayer(id: Long, all: Boolean) = run {
        val n = project.call("clear_layer", obj("layer" to id, "frame" to frame, "all" to all))
        message = if ((n as? Number)?.toInt() == 0) "الطبقة فارغة أصلاً" else "انمسح $n خط"
    }
    /** طبقة جديدة فوقها مقصوصة عليها: الرسم يطلع داخل حدود الرسمة الي تحت بس (مثل ibisPaint). */
    fun drawAboveOnly(id: Long) = run {
        val idx = project.summary.layers.indexOfFirst { it.id == id }
        project.begin()
        try {
            val r = project.exec(cmd("add_layer", "name" to "تلوين فوق ${project.summary.layers.getOrNull(idx)?.name ?: ""}")) as? JSONObject
            val nid = r?.optLong("id")?.takeIf { it > 0 } ?: project.summary.layers.last().id
            project.exec(cmd("move_layer", "id" to nid, "to" to idx + 1))
            project.exec(cmd("set_layer", "id" to nid, "clip" to id))
            layerId = nid
        } finally { project.commit() }
        message = "ارسم هسه: الرسم يطلع داخل الرسمة الي تحت بس"
    }

    /** صورة من معرض الجوال تصير طبقة صورة بنص اللوحة (تتحرك وتنربط بعظمة مثل أي طبقة). */
    fun addImageLayer(name: String, src: android.graphics.Bitmap, opacity: Float = 1f) = run {
        val k = (2048f / maxOf(src.width, src.height)).coerceAtMost(1f)
        val bmp = if (k < 1f) android.graphics.Bitmap.createScaledBitmap(src, (src.width * k).toInt().coerceAtLeast(1), (src.height * k).toInt().coerceAtLeast(1), true) else src
        val asset = project.addImageAsset(name, bmp)
        val r = project.call("add_image_layer", JSONObject().put("asset", asset).put("name", name)) as? JSONObject
        r?.optLong("id")?.takeIf { it > 0 }?.let { layerId = it }
        if (opacity < 1f) {
            // صورة مرجع: شفافة حتى ترسم فوقها، وطبقة رسم جديدة فوقها جاهزة
            project.exec(cmd("set_layer", "id" to layerId, "opacity" to opacity.toDouble()))
            addLayer()
            message = "انضافت الصورة شفافة ${(opacity * 100).toInt()}٪ وفوقها طبقة رسم. غير شفافيتها من لوحة الطبقات."
        } else message = "انضافت الصورة كطبقة. شفافيتها تغيرها من لوحة الطبقات، وتكدر تحركها أو تربطها بعظمة."
    }

    /** إيقاف الحركة: صورة الكاميرا تصير طبقة صورة تبين بس بهالإطار، وبعدها نروح للإطار الجاي. */
    fun addStopMotionFrame(src: android.graphics.Bitmap) = run {
        val f = frame
        val n = project.summary.layers.count { it.name.startsWith("لقطة") } + 1
        val s = project.summary
        val k = minOf(s.width.toFloat() / src.width, s.height.toFloat() / src.height).coerceAtMost(1f)
        val bmp = if (k < 1f) android.graphics.Bitmap.createScaledBitmap(src, (src.width * k).toInt().coerceAtLeast(1), (src.height * k).toInt().coerceAtLeast(1), true) else src
        project.begin()
        try {
            val asset = project.addImageAsset("لقطة $n", bmp)
            val r = project.call("add_image_layer", JSONObject().put("asset", asset).put("name", "لقطة $n")) as? JSONObject
            val id = r?.optLong("id")?.takeIf { it > 0 } ?: throw EngineError("ما انضافت اللقطة")
            fun key(fr: Int, v: Float) = project.exec(cmd("set_key", "target" to JSONObject().put("type", "layer").put("id", id), "channel" to "opacity",
                "frame" to fr.toFloat(), "value" to v, "interp" to JSONObject().put("kind", "step")))
            if (f > 0) key(0, 0f)
            key(f, 1f)
            if (f + 1 < s.frames) key(f + 1, 0f)
            layerId = id
        } finally { project.commit() }
        onion = true
        if (f + 1 < project.summary.frames) frame = f + 1
        message = "انحفظت اللقطة $n بالإطار ${f + 1}. قشر البصل شغّال حتى تطابق اللقطة الجاية."
    }

    fun setLayer(id: Long, vararg kv: Pair<String, Any?>) = run { project.exec(cmd("set_layer", "id" to id, *kv)) }

    fun removeLayer(id: Long) = run {
        if (project.summary.layers.size <= 1) throw EngineError("يجب أن تبقى طبقة واحدة على الأقل")
        project.exec(cmd("remove_layer", "id" to id))
        if (layerId == id) layerId = project.summary.layers.last().id
        clearSelection()
    }

    fun moveLayer(id: Long, to: Int) = run { project.exec(cmd("move_layer", "id" to id, "to" to to)) }

    fun duplicateLayer(id: Long) = run {
        val doc = project.query("doc", JSONObject()) as JSONObject
        val layers = doc.getJSONArray("layers")
        for (i in 0 until layers.length()) {
            val l = layers.getJSONObject(i)
            if (l.getLong("id") != id) continue
            l.put("id", 0); l.put("name", l.getString("name") + " نسخة")
            val cells = l.optJSONArray("cells")
            if (cells != null) for (c in 0 until cells.length()) {
                val ss = cells.getJSONObject(c).getJSONArray("strokes")
                for (k in 0 until ss.length()) ss.getJSONObject(k).put("id", 0)
            }
            project.exec(cmd("insert_layer", "index" to i + 1, "layer" to l))
            layerId = project.summary.layers.getOrNull(i + 1)?.id ?: layerId
            return@run
        }
    }

    // ───── الإطارات والمفاتيح ─────
    /** رسومات وسيطة بين الرسمة الي قبل الإطار الحالي والرسمة الي بعده. */
    /** الرسمتين الي حول الإطار الحالي (البداية والنهاية) للرسومات الوسيطة. */
    fun inbetweenRange(): Pair<Int, Int> {
        val l = layer ?: throw EngineError("اختار طبقة رسم")
        val a = l.cells.filter { it.frame <= frame }.maxByOrNull { it.frame } ?: throw EngineError("ارسم رسمة قبل هذا الإطار")
        val b = l.cells.filter { it.frame > frame }.minByOrNull { it.frame } ?: throw EngineError("ارسم رسمة ثانية بعد هذا الإطار (خلية جديدة)")
        return a.frame to b.frame
    }
    fun inbetween(step: Int = 1, ease: JSONObject? = null) = run {
        val (a, b) = inbetweenRange()
        val args = obj("layer" to layerId, "from" to a, "to" to b, "step" to step)
        if (ease != null) args.put("ease", ease)
        val n = project.call("inbetween", args)
        message = "انرسمت $n رسمة وسيطة بين الإطار ${a + 1} والإطار ${b + 1}"
    }
    /** مساعد المسافات: مكان كل رسمة وسيطة (0..1) حسب التسهيل. */
    fun spacingChart(a: Int, b: Int, step: Int, ease: JSONObject): List<Pair<Int, Float>> = runCatching {
        val r = project.call("spacing_chart", obj("from" to a, "to" to b, "step" to step).put("ease", ease), touch = false) as JSONArray
        (0 until r.length()).map { r.getJSONObject(it).let { o -> o.getInt("frame") to o.getDouble("t").toFloat() } }
    }.getOrDefault(emptyList())

    /** إعادة توقيت الرسمات: كل رسمة تثبت hold إطار (على الواحد/الاثنين/الثلاثة). */
    fun retime(hold: Int) = run {
        val r = project.call("retime", obj("layer" to layerId, "hold" to hold)) as org.json.JSONObject
        message = "صارت الرسمات على ${listOf("", "الواحد", "الاثنين", "الثلاثة", "الأربعة")[hold.coerceIn(1, 4)]} — الحركة تخلص بالإطار ${r.optInt("frames")}"
    }
    /** خطوط تركيز (نحو وسط المشهد) أو خطوط سرعة متوازية، بلون الفرشاة الحالي. */
    fun speedLines(kind: String) = run {
        val sm = project.summary
        val n = project.call("speed_lines", obj("layer" to layerId, "frame" to frame, "x" to sm.width / 2f, "y" to sm.height / 2f, "kind" to kind,
            "count" to if (kind == "radial") 90 else 40, "width" to size.coerceIn(1f, 30f), "color" to (color.toLong() and 0xFFFFFFFFL)))
        message = "انرسم $n خط ${if (kind == "radial") "تركيز" else "سرعة"} — تكدر تمسح الزايد بالممحاة"
    }

    /** معادلة حركة على الطبقة كلها → مفاتيح لكل إطار. */
    fun bakeExpression(layer: Long, channel: String, expr: String) = run {
        val n = project.call("bake_expression", obj("target" to JSONObject().put("type", "layer").put("id", layer), "channel" to channel, "expr" to expr))
        message = "انحسبت المعادلة على $n إطار"
    }
    /** المكرّر: نسخ رمز بشبكة/دائرة/خط. */
    fun duplicateSymbol(layer: Long, kind: String, count: Int, spacing: Float) = run {
        val r = project.call("duplicate_symbol", obj("layer" to layer, "kind" to kind, "count" to count, "spacing" to spacing, "frame" to frame)) as JSONObject
        message = "انضافت ${r.getJSONArray("ids").length()} نسخة — تعديل الأصل يبين بكلها"
    }

    /** رمز: نسخة حيّة من رسمة الطبقة (تعديل الأصل يبين بكل النسخ). */
    fun symbolInstance(layer: Long) = run {
        val r = project.call("symbol_instance", obj("layer" to layer, "frame" to frame)) as org.json.JSONObject
        layerId = r.optLong("id")
        message = "انضافت نسخة رمز — حرّكها من الطبقات، وأي تعديل على الأصل يبين بيها"
    }
    fun symbolUnlink(layer: Long) = run { project.call("symbol_unlink", obj("layer" to layer)); message = "صارت رسمة مستقلة" }
    /** حركة الطبقة بإطار: [س، ص، دوران°، حجم]. */
    fun layerMotion(layer: Long): FloatArray = runCatching {
        val a = project.call("layer_motion", obj("layer" to layer, "frame" to frame), touch = false) as org.json.JSONArray
        FloatArray(4) { a.getDouble(it).toFloat() }
    }.getOrDefault(floatArrayOf(0f, 0f, 0f, 1f))
    /** يحط مفتاح حركة للطبقة كلها بهذا الإطار (x, y, rot بالدرجات, sx للحجم). */
    fun setLayerMotion(layer: Long, channel: String, v: Float) = run {
        val value = if (channel == "rot") Math.toRadians(v.toDouble()) else v.toDouble()
        if (channel == "rot" || channel == "sx") project.call("ensure_pivot", obj("layer" to layer, "frame" to frame), touch = false)
        project.exec(cmd("set_key", "target" to JSONObject().put("type", "layer").put("id", layer), "channel" to channel, "frame" to frame.toDouble(), "value" to value, "interp" to JSONObject().put("kind", "ease")))
    }

    /** مسار الحركة المرسوم: الطبقة تمشي على آخر خط بطبقة المسار من الإطار الحالي لآخر المشهد. */
    fun followPath(layer: Long, pathLayer: Long, orient: Boolean) = run {
        val to = project.summary.frames - 1
        if (frame >= to) throw EngineError("روح لإطار البداية قبل آخر المشهد")
        val r = project.call("follow_path", obj("layer" to layer, "path_layer" to pathLayer, "from" to frame, "to" to to, "orient" to orient)) as org.json.JSONObject
        message = "الطبقة تمشي على المسار من الإطار ${frame + 1} للإطار ${to + 1} (${r.optInt("keys")} مفتاح) — تكدر تخفي طبقة المسار"
    }
    /** «ارسم مسار»: طبقة جديدة للخط، وأول ما ترفع إصبعك الشخصية تمشي عليه. */
    var pathDraw: Pair<Long, Long>? by mutableStateOf(null) // (طبقة المسار، طبقة الشخصية)
        private set
    fun startPathDraw() = run {
        if (frame >= project.summary.frames - 1) throw EngineError("روح لإطار البداية قبل آخر المشهد")
        val who = layerId
        addLayer()
        project.exec(cmd("set_layer", "id" to layerId, "name" to "مسار الحركة"))
        pathDraw = layerId to who
        mode = Mode.Draw; tool = Tool.Brush; lab = null
        message = "ارسم خط المسار بإصبعك: الشخصية تمشي عليه"
    }
    fun finishPathDraw() = run {
        val (path, who) = pathDraw ?: return@run
        pathDraw = null
        val from = frame; val to = project.summary.frames - 1
        project.call("follow_path", obj("layer" to who, "path_layer" to path, "from" to from, "to" to to, "character" to true))
        // رجلين تمشي بمكانها والمسار يشيلها (إذا ماكو رجلين معروفة تبقى تنزلق)
        val walked = runCatching { project.call("apply_preset", obj("name" to "walk_in_place", "from" to from, "to" to to)) }.isSuccess
        project.exec(cmd("set_layer", "id" to path, "visible" to false))
        layerId = who; mode = Mode.Animate
        message = if (walked) "الشخصية تمشي على المسار — دوس تشغيل" else "تتحرك على المسار (ما لگيت رجلين للمشي)"
    }

    /** ذهاب وإياب: الحركة ترجع بالعكس لأولها. */
    fun pingPong() = run {
        val r = project.call("ping_pong", obj("layer" to layerId)) as org.json.JSONObject
        message = "انضافت الرجعة بالعكس — الحركة صارت ${r.optInt("frames")} إطار"
    }

    /** يحوّل نص (عربي أو غيره) لشكل مرسوم: كل الحروف خط واحد مملوء، والفتحات داخل الحروف تبقى فاضية. */
    fun addText(text: String, size: Float, x: Float, y: Float, bold: Boolean) = run {
        if (text.isBlank()) return@run
        val s = textStroke(text, size, x, y, bold)
        if (layer?.kind != "draw") addLayer()
        project.exec(cmd("add_strokes", "layer" to layerId, "frame" to frame, "strokes" to JSONArray(listOf(s))))
    }

    /** كتابة متحركة: النص يطلع حرف حرف (أو كلمة كلمة) من الإطار الحالي، كل خطوة تبقى [hold] إطار. */
    fun animateText(text: String, size: Float, x: Float, y: Float, bold: Boolean, words: Boolean, hold: Int) = run {
        if (text.isBlank()) return@run
        val steps = ArrayList<String>()
        if (words) { val parts = text.split(Regex("(?<=\\s)")); var acc = ""; parts.forEach { acc += it; if (it.isNotBlank()) steps += acc } }
        else { for (i in 1..text.length) if (!text[i - 1].isWhitespace()) steps += text.substring(0, i) }
        val total = project.summary.frames
        if (frame + (steps.size - 1) * hold >= total) throw EngineError("النص يحتاج ${steps.size * hold} إطار وباقي ${total - frame} بس: زيد طول المشهد أو قلّل الانتظار")
        project.begin()
        try {
            addLayer()
            project.exec(cmd("set_layer", "id" to layerId, "name" to "كتابة: ${text.take(12)}"))
            steps.forEachIndexed { i, str ->
                val f = frame + i * hold
                if (f != 0) project.exec(cmd("add_cell", "layer" to layerId, "frame" to f, "copy" to false))
                project.exec(cmd("add_strokes", "layer" to layerId, "frame" to f, "strokes" to JSONArray(listOf(textStroke(str, size, x, y, bold)))))
            }
        } catch (e: Throwable) { project.call("rollback", touch = false); throw e } finally { project.commit() }
        message = "الكتابة تطلع على ${steps.size} خطوة"
    }

    private fun textStroke(text: String, size: Float, x: Float, y: Float, bold: Boolean): JSONObject {
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            textSize = size; typeface = android.graphics.Typeface.create(android.graphics.Typeface.DEFAULT, if (bold) android.graphics.Typeface.BOLD else android.graphics.Typeface.NORMAL)
            textAlign = android.graphics.Paint.Align.CENTER
        }
        val path = android.graphics.Path()
        val lines = text.lines()
        lines.forEachIndexed { i, line ->
            val p = android.graphics.Path(); paint.getTextPath(line, 0, line.length, x, y + i * size * 1.25f, p); path.addPath(p)
        }
        val contours = textContours(path, (size / 60f).coerceAtLeast(0.6f))
        if (contours.isEmpty()) throw EngineError("ما كدرت أرسم هالنص")
        // كل الحروف بخط واحد: نربط الكنتورات بجسر يروح ويرجع حتى يتلاغى، وقاعدة اللف تخلي فتحات الحروف فاضية
        val pts = ArrayList<Pair<Float, Float>>()
        val anchor = contours[0][0]
        contours.forEachIndexed { i, c -> if (i > 0) pts += anchor; pts += c; pts += c[0]; if (i > 0) pts += anchor }
        val arr = JSONArray(pts.map { JSONObject().put("x", it.first.toDouble()).put("y", it.second.toDouble()).put("p", 1.0) })
        val c = color.toLong() and 0xFFFFFFFFL
        return JSONObject().put("id", 0).put("color", c).put("width", 0.5).put("brush", "marker").put("opacity", opacity.toDouble())
            .put("points", arr).put("closed", true).put("fill", c)
    }

    /** مؤثرات طبقة من ملف المشروع. */
    /** المؤثرات المطفية بمحرر العقد (نفس ترتيب المؤثرات). */
    fun layerEffectsOff(id: Long): List<Boolean> = runCatching {
        val l = (project.call("layer", JSONObject().put("id", id), touch = false) as JSONObject).optJSONArray("effects_off") ?: return emptyList()
        (0 until l.length()).map { l.optBoolean(it) }
    }.getOrDefault(emptyList())

    /** يحفظ سلسلة المؤثرات ويا حالة كل عقدة (شغّالة/مطفية) بأمر واحد ينرجع بالتراجع. */
    fun setEffectChain(id: Long, fx: List<JSONObject>, off: List<Boolean>) = run {
        project.call("set_effects", JSONObject().put("layer", id).put("effects", org.json.JSONArray(fx)).put("off", org.json.JSONArray(fx.indices.map { off.getOrElse(it) { false } })))
    }

    fun layerEffects(id: Long): List<JSONObject> = runCatching {
        val l = (project.call("layer", JSONObject().put("id", id), touch = false) as JSONObject).optJSONArray("effects") ?: return emptyList()
        (0 until l.length()).map { l.getJSONObject(it) }
    }.getOrDefault(emptyList())

    /** تكرار حركة العظمة المختارة (أو كل العظام المتحركة إذا ماكو مختارة) لحد نهاية المشهد. */
    fun toggleCycle() = run {
        val cur = project.call("cycles", JSONObject(), touch = false) as JSONArray
        val on = (0 until cur.length()).map { cur.getJSONObject(it).optLong("id") }.toSet()
        val bones = selBone?.let { listOf(it) } ?: project.summary.tracks.filter { it.targetType == "bone" }.map { it.targetId }.distinct()
        if (bones.isEmpty()) throw EngineError("ماكو حركة حتى تتكرر: حط مفاتيح أول")
        val enable = bones.any { it !in on }
        if (bones.size > 1) project.begin()
        bones.forEach { project.exec(cmd("set_cycle", "target" to JSONObject().put("type", "bone").put("id", it), "on" to enable)) }
        if (bones.size > 1) project.commit()
        message = if (enable) "الحركة صارت تتكرر لنهاية المشهد" else "انطفى التكرار"
    }

    /** اتجاهات المسطرة المسموحة لخط يبدي من (x,y). */
    fun rulerDirs(x: Float, y: Float): List<Pair<Float, Float>> {
        val w = project.summary.width.toFloat(); val h = project.summary.height.toFloat()
        fun to(px: Float, py: Float): Pair<Float, Float> { val dx = px - x; val dy = py - y; val l = kotlin.math.hypot(dx, dy).coerceAtLeast(1e-3f); return dx / l to dy / l }
        val a = Math.toRadians(rulerAngle.toDouble())
        return when (ruler) {
            1 -> listOf(kotlin.math.cos(a).toFloat() to kotlin.math.sin(a).toFloat(), -kotlin.math.sin(a).toFloat() to kotlin.math.cos(a).toFloat())
            2 -> listOf(to(vp1x * w, horizon * h), 1f to 0f, 0f to 1f)
            3 -> listOf(to(vp1x * w, horizon * h), to(vp2x * w, horizon * h), 0f to 1f)
            else -> emptyList()
        }
    }

    /** إطارات البصل (قبل وبعد) ويا شفافيتها. */
    fun onionFrames(): List<Pair<Int, Float>> {
        val n = project.summary.frames
        val keys = if (onionKeysOnly) layer?.cells?.map { it.frame }?.sorted().orEmpty() else emptyList()
        fun near(dir: Int, count: Int): List<Int> =
            if (onionKeysOnly) (if (dir < 0) keys.filter { it < frame }.takeLast(count).reversed() else keys.filter { it > frame }.take(count))
            else (1..count).map { frame + dir * it }.filter { it in 0 until n }
        return near(-1, onionBefore).mapIndexed { i, f -> -(f + 1) to 0.32f * (1f - i / (onionBefore + 1f)) } +
            near(1, onionAfter).mapIndexed { i, f -> (f + 1) to 0.32f * (1f - i / (onionAfter + 1f)) }
    }

    fun newCell(copy: Boolean) = run { project.exec(cmd("add_cell", "layer" to layerId, "frame" to frame, "copy" to copy)) }
    fun removeCell() = run {
        val l = layer ?: return@run
        if (l.cells.none { it.frame == frame }) throw EngineError("لا توجد خلية رسم تبدأ عند هذا الإطار")
        project.exec(cmd("remove_cell", "layer" to layerId, "frame" to frame))
    }
    /** يغيّر طريقة الحركة من مفاتيح هذا الإطار للي بعدها (للعظمة المختارة أو للكل). */
    /** تدرّج لكل الأشكال المعبّاة بالخلية الحالية (أو يشيله إذا null). */
    fun setGradient(radial: Boolean?, color2: Int, angle: Float = 0f) = run {
        val g: Any = if (radial == null) JSONObject.NULL else JSONObject().put("radial", radial).put("color2", color2.toLong() and 0xFFFFFFFFL).put("angle", angle.toDouble())
        val n = project.call("set_gradient", obj("layer" to layerId, "frame" to frame, "gradient" to g))
        message = if (radial == null) "انشال التدرّج" else "صار تدرّج على $n شكل"
    }

    var patternSize by mutableFloatStateOf(16f)
    var patternAngle by mutableFloatStateOf(0f)
    /** نقش للأشكال المعبّاة: لون التعبئة خلفية واللون الحالي لون النقش. */
    fun setPattern(kind: Int, color2: Int, size: Float, angle: Float) = run {
        val g = JSONObject().put("color2", color2.toLong() and 0xFFFFFFFFL).put("pattern", kind).put("size", size.toDouble()).put("angle", angle.toDouble())
        val n = project.call("set_gradient", obj("layer" to layerId, "frame" to frame, "gradient" to g))
        message = "صار نقش على $n شكل"
    }

    fun setInterp(kind: String, label: String) = setInterpObj(JSONObject().put("kind", kind), label)
    fun setInterpObj(interp: JSONObject, label: String) = run {
        val n = project.call("set_interp_at", obj("frame" to frame, "bone" to selBone, "interp" to interp))
        if (n == 0) throw EngineError("ماكو مفاتيح بهذا الإطار؛ حط مفتاح أولاً")
        message = "صارت الحركة من هذا الإطار: $label"
    }

    fun clearKeys() = run {
        val n = project.call("clear_keys_at", obj("frame" to frame, "bone" to selBone))
        if (n == 0) throw EngineError("لا توجد مفاتيح عند هذا الإطار")
    }
    fun setTiming(fps: Int, frames: Int) = run {
        project.exec(cmd("set_doc", "fps" to fps, "frames" to frames))
        frame = frame.coerceAtMost(frames - 1)
    }

    // ───── العظام ─────
    fun autoRig() = run {
        val r = project.call("auto_rig", obj("frame" to frame, "bind" to true)) as JSONObject
        message = "تم إنشاء ${project.summary.bones.size} عظمة وربط الخطوط تلقائياً.\nالثقة: ${(r.optDouble("confidence") * 100).toInt()}٪\n${r.optString("note")}"
    }
    fun bindLayerAuto() = run {
        val n = project.call("bind_layer", obj("layer" to layerId, "auto" to true))
        message = "تم ربط $n خط بالعظام بأوزان تلقائية (عظمتان لكل نقطة)."
    }
    fun unbindLayer() = run { project.call("bind_layer", obj("layer" to layerId, "auto" to false)) }
    fun attachLayerRigid() = run {
        val b = selBone ?: throw EngineError("اختر عظمة أولاً")
        setLayer(layerId, "bone" to b)
    }
    fun detachLayer() = setLayer(layerId, "bone" to null)
    fun deleteBone() = run {
        val b = selBone ?: throw EngineError("اختر عظمة أولاً")
        project.exec(cmd("remove_bone", "id" to b)); selBone = null
    }
    fun renameBone(name: String) = run { project.call("rename_bone", obj("bone" to selBone, "name" to name)) }
    fun makeIk() = run {
        project.call("ik_chain", obj("bone" to (selBone ?: throw EngineError("اختر عظمة الطرف (مثل الساعد)")), "length" to 2))
        poseMode = PoseMode.Ik
        message = "تم إنشاء سلسلة IK بعظمتين. اسحب طرف العظمة لتحريك السلسلة."
    }

    fun boneTips(): List<Triple<Long, Float, Float>> {
        val b = project.bones(frame.toFloat())
        val n = if (b.isEmpty()) 0 else b[0].toInt()
        return (0 until n).map { k -> val o = 1 + k * 8; Triple(b[o].toLong(), b[o + 3], b[o + 4]) }
    }

    fun dist(ax: Float, ay: Float, bx: Float, by: Float) = hypot(ax - bx, ay - by)
}

/** يقسم المسار لكنتورات نقاط متباعدة بمسافة step. */
fun textContours(path: android.graphics.Path, step: Float): List<List<Pair<Float, Float>>> {
    val out = ArrayList<List<Pair<Float, Float>>>()
    val pm = android.graphics.PathMeasure(path, true)
    val pos = FloatArray(2)
    do {
        val len = pm.length
        if (len < step * 2) continue
        val n = (len / step).toInt().coerceIn(4, 2000)
        out += (0 until n).map { k -> pm.getPosTan(len * k / n, pos, null); pos[0] to pos[1] }
    } while (pm.nextContour())
    return out
}

/** غير معروف، ذراع يسار، ذراع يمين، رجل يسار، رجل يمين، راس، جذع، ذيل وأجنحة. */
private val LIMB_COLORS = intArrayOf(0xFF9E9E9E.toInt(), 0xFF2EA8E6.toInt(), 0xFFF43D4E.toInt(), 0xFF2DBE60.toInt(), 0xFFFF8A1E.toInt(), 0xFFFFC928.toInt(), 0xFF9B2C7A.toInt(), 0xFF00B8A9.toInt())
