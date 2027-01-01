package com.risha.studio.perform

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Matrix
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.risha.studio.ui.*
import com.risha.studio.workspace.DarkPanel
import com.risha.studio.workspace.Mode
import com.risha.studio.workspace.WorkState
import com.risha.studio.workspace.sceneCharacters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.Executors
import kotlin.math.max
import kotlin.math.min

/** شنو ينسجل بهالمرة؛ الباقي يبقى مثل ما هو على الخط الزمني. */
enum class Take(val label: String, val only: List<String>?, val face: Boolean = true, val pose: Boolean = true) {
    All("سجّل كلشي", null), Face("الوجه بس", listOf("eyes", "gaze", "mouth", "brows", "head"), pose = false), Body("الجسم بس", listOf("arms", "fingers", "legs", "body"), face = false),
    // دبلجة فوق التسجيل: جزء واحد كل مرة والباقي ما ينلمس
    Mouth("الفم بس", listOf("mouth"), pose = false), Arms("الإيدين بس", listOf("arms", "fingers"), face = false), Legs("الرجلين بس", listOf("legs"), face = false)
}

/** لقطة من الكاميرا جاهزة للعرض: معكوسة مثل المراية، ونقاط وجهك وجسمك فوگها. */
/** نفس قاعدة المحرك: مبيّنة، أو جوه الصورة والقارئ شبه متأكد. الي ينرسم هو الي يحرك الشخصية. */
fun seen(b: FloatArray, i: Int): Boolean { val v = b[i * 3 + 2]; return v > 0.5f || v > 0.2f && b[i * 3] in -0.03f..1.03f && b[i * 3 + 1] in -0.03f..1.03f }

class CamShot(val bmp: Bitmap, val face: FloatArray?, val body: FloatArray?, val hands: List<FloatArray> = emptyList(), val face2: FloatArray? = null, val body2: FloatArray? = null)

/**
 * الأداء الحي: الكاميرا يسار والشخصية يمين. وجهك (وإيديك) يحركوها مباشرة، أو صوتك بس.
 * التسجيل ينكتب مفاتيح عادية على الخط الزمني من الإطار الحالي، بخطوة تراجع وحدة.
 */
@Composable
fun PerformScreen(st: WorkState, voiceOnly: Boolean, onVideo: () -> Unit = {}, onClose: () -> Unit) {
    val ctx = LocalContext.current; val owner = LocalLifecycleOwner.current; val scope = rememberCoroutineScope()
    val cast by produceState<List<Pair<String, String>>?>(null) { value = withContext(Dispatchers.Default) { sceneCharacters(st.project) } }
    var picked by remember { mutableStateOf<String?>(null) }
    // الجسم شغال من البداية: ترفع إيدك فترتفع إيده بدون ما تدور على زر
    var body by remember { mutableStateOf(true) }
    // شخصين قدام الكاميرا، كل واحد شخصيته
    var duo by remember { mutableStateOf(false) }
    var picked2 by remember { mutableStateOf<String?>(null) }
    // نسجل طبقة طبقة: الجسم مرة، وبعده الوجه فوگه بدون ما ينمسح
    var take by remember { mutableStateOf(Take.All) }
    var fingers by remember { mutableStateOf(true) }
    var sound by remember { mutableStateOf(true) }
    var gain by remember { mutableFloatStateOf(1f) }
    // تصوّر وحدك من بعيد: عد أطول، وآخر ثانيتين (رجعتك للجوال) تنقص
    var alone by remember { mutableStateOf(false) }
    var front by remember { mutableStateOf(true) }
    var session by remember { mutableStateOf<PerformSession?>(null) }
    var mic by remember { mutableStateOf<Mic?>(null) }
    var shot by remember { mutableStateOf<CamShot?>(null) }
    val able = voiceOnly || Tracker.supported
    var problem by remember { mutableStateOf(if (able) null else "هالجهاز ما يدعم قراءة الوجه (يحتاج أندرويد 9 وفوگ). استعمل «حرّك فمها بصوتك».") }
    var loading by remember { mutableStateOf<Float?>(null) }
    var modelsRev by remember { mutableIntStateOf(0) }
    var count by remember { mutableIntStateOf(0) }
    var secs by remember { mutableFloatStateOf(0f) }
    var saving by remember { mutableStateOf(false) }
    var level by remember { mutableStateOf(floatArrayOf(0f, 0f)) }

    fun has(p: String) = ContextCompat.checkSelfPermission(ctx, p) == PackageManager.PERMISSION_GRANTED
    var camOk by remember { mutableStateOf(has(Manifest.permission.CAMERA)) }
    var micOk by remember { mutableStateOf(has(Manifest.permission.RECORD_AUDIO)) }
    var asked by remember { mutableStateOf(false) }
    val perms = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        camOk = has(Manifest.permission.CAMERA); micOk = has(Manifest.permission.RECORD_AUDIO); asked = true
    }
    LaunchedEffect(Unit) {
        val need = listOfNotNull(Manifest.permission.CAMERA.takeIf { !voiceOnly && !camOk }, Manifest.permission.RECORD_AUDIO.takeIf { !micOk })
        if (need.isNotEmpty()) runCatching { perms.launch(need.toTypedArray()) } else asked = true
        st.playing = false
    }

    // الشخصية: جلسة جديدة كل ما يتغير الاختيار
    val who = picked ?: cast?.firstOrNull()?.first
    val ready = cast != null
    val who2 = if (duo && !voiceOnly) picked2?.takeIf { it != who } ?: cast?.firstOrNull { it.first != who }?.first else null
    DisposableEffect(ready, who, who2, body, take) {
        var s: PerformSession? = null; var gone = false
        if (ready) scope.launch {
            val made = withContext(Dispatchers.Default) { runCatching { PerformSession(st.project, st.frame, who, body, if (voiceOnly) listOf("mouth") else take.only, who2).also { it.start() } } }
            made.onSuccess { if (gone) withContext(Dispatchers.Default) { it.close() } else { s = it; session = it; if (able) problem = null } }
                .onFailure { problem = it.message; session = null }
        }
        onDispose { gone = true; session = null; s?.let { x -> Thread { x.close() }.start() } }
    }

    LaunchedEffect(session, gain) { session?.gain = gain }
    // المايك
    DisposableEffect(session, micOk, sound || voiceOnly) {
        val s = session
        val m = if (s != null && micOk && (sound || voiceOnly)) Mic(s, voiceOnly).also { it.start() } else null
        mic = m
        onDispose { mic = null; m?.let { x -> Thread { x.stop() }.start() } }
    }
    LaunchedEffect(mic) { while (isActive) { level = mic?.level ?: floatArrayOf(0f, 0f); mic?.error?.let { problem = it }; delay(60) } }
    LaunchedEffect(session) { while (isActive) { secs = session?.recorded ?: 0f; delay(100) } }

    // الشاشة ما تنطفي وأنت واگف بعيد تسجل
    val here = androidx.compose.ui.platform.LocalView.current
    DisposableEffect(here) { val was = here.keepScreenOn; here.keepScreenOn = true; onDispose { here.keepScreenOn = was } }

    // الكاميرا
    // الشخصية بيها رسمات إيد أو عظام أصابع: نقرا أصابعك
    // شخصية بلا إيدين ولا رجلين (راس بس): ما نشغل قارئ الجسم بلا فايدة
    val limbs = session?.parts?.any { it == "arms" || it == "legs" } ?: true
    // نقاط الكف تفيد الذراع هم: تبيّن وين إيدك حتى لو كوعك برا الصورة
    val hands = body && limbs && fingers
    val models = listOfNotNull(Model.Face, Model.Pose.takeIf { body && limbs }, Model.Hand.takeIf { hands })
    val missing = remember(body, hands, modelsRev) { models.filter { !it.ready(ctx) } }
    if (!voiceOnly && able) DisposableEffect(session, camOk, front, hands, limbs, missing.isEmpty()) {
        val s = session
        val exec = Executors.newSingleThreadExecutor(); var tracker: Tracker? = null; var gone = false; var provider: ProcessCameraProvider? = null
        var eye: ImageAnalysis? = null
        // لفّيت الموبايل 180 درجة: النظام ما يخبر الشاشة، فنسمع من الشاشة نفسها حتى الصورة ما تنقلب
        val turns = object : android.hardware.display.DisplayManager.DisplayListener {
            override fun onDisplayChanged(id: Int) { here.display?.let { d -> if (d.displayId == id) eye?.targetRotation = d.rotation } }
            override fun onDisplayAdded(id: Int) {}
            override fun onDisplayRemoved(id: Int) {}
        }
        val screens = ctx.getSystemService(android.hardware.display.DisplayManager::class.java)
        screens?.registerDisplayListener(turns, android.os.Handler(android.os.Looper.getMainLooper()))
        if (s != null && camOk && missing.isEmpty()) {
            val future = ProcessCameraProvider.getInstance(ctx)
            future.addListener({
                if (gone) return@addListener
                runCatching {
                    val p = future.get(); provider = p
                    val sel = if (front && p.hasCamera(CameraSelector.DEFAULT_FRONT_CAMERA)) CameraSelector.DEFAULT_FRONT_CAMERA else CameraSelector.DEFAULT_BACK_CAMERA
                    val an = ImageAnalysis.Builder().also { b -> here.display?.let { b.setTargetRotation(it.rotation) }; steadyRate(p, sel, b) }.setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                        .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
                        .setResolutionSelector(ResolutionSelector.Builder().setResolutionStrategy(ResolutionStrategy(android.util.Size(640, 480), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER)).build()).build()
                    val pool = ShotPool(); var lastT = -1f
                    an.setAnalyzer(exec) { img ->
                        // خطأ بصورة وحدة ما يوگف التطبيق
                        try {
                            val tr = tracker ?: Tracker(ctx, body && limbs, wantHands = hands, people = s.people).also { tracker = it }
                            // وقت التقاط الصورة، مو وقت وصولها: الشفايف تبقى ويا صوتك
                            val t = (s.now() - lagOf(img.imageInfo.timestamp, android.os.SystemClock.elapsedRealtimeNanos(), System.nanoTime())).coerceAtLeast(lastT + 0.001f); lastT = t
                            val up = pool.upright(img.toBitmap(), img.imageInfo.rotationDegrees)
                            val all = tr.readAll(up, t, (t * 1000).toLong()); val r = all[0]
                            s.feed(all.map { it.json })
                            val view = pool.mirror(up, front)
                            shot = CamShot(view, r.face, r.body, r.hands, all.getOrNull(1)?.face, all.getOrNull(1)?.body)
                        } catch (e: Throwable) {
                            android.util.Log.w("Risha", "track", e)
                            if (tracker == null) { problem = "ما اشتغل قارئ الوجه: ${e.message?.take(140)}"; an.clearAnalyzer() }
                        } finally { img.close() }
                    }
                    eye = an
                    p.unbindAll(); p.bindToLifecycle(owner, sel, an)
                }.onFailure { problem = "ما اشتغلت الكاميرا: ${it.message}" }
            }, ContextCompat.getMainExecutor(ctx))
        }
        onDispose { gone = true; screens?.unregisterDisplayListener(turns); runCatching { provider?.unbindAll() }; exec.execute { tracker?.close() }; exec.shutdown(); shot = null }
    }

    fun stopRecording(keep: Boolean) {
        val s = session ?: return
        if (!s.recording || saving) return
        if (!keep) { s.cancelRecording(); return }
        saving = true
        val audio = mic?.take()
        scope.launch {
            val r = withContext(Dispatchers.Default) { runCatching { s.finish(audio, if (alone) 2f else 0f) } }
            saving = false
            r.onSuccess { o ->
                val n = o?.optInt("keys") ?: 0
                st.mode = Mode.Animate; st.frame = s.from; if (audio != null) st.audioRev++
                st.playing = true
                st.message = "انحفظ الأداء: $n مفتاح من الإطار ${s.from + 1} إلى ${(o?.optInt("to") ?: s.from) + 1}" + if (audio != null) "، ويا صوتك" else ""
                onClose()
            }.onFailure { problem = "ما انحفظ الأداء: ${it.message}"; s.calibrate() }
        }
    }
    // إجاك اتصال أو طلعت من ريشة وأنت تسجل: الي سجلته ينحفظ وما يضيع
    val stopNow by rememberUpdatedState { stopRecording(true) }
    DisposableEffect(owner) {
        val o = androidx.lifecycle.LifecycleEventObserver { _, e -> if (e == androidx.lifecycle.Lifecycle.Event.ON_STOP && session?.recording == true) stopNow() }
        owner.lifecycle.addObserver(o); onDispose { owner.lifecycle.removeObserver(o) }
    }
    val close = { session?.cancelRecording(); onClose() }
    BackHandler { if (session?.recording == true) stopRecording(true) else close() }
    // دقيقتين حد التسجيل الواحد حتى الذاكرة تبقى خفيفة
    LaunchedEffect(secs > 120f) { if (secs > 120f) stopRecording(true) }

    var linking by remember { mutableStateOf(false) }
    val switches = remember(session) { runCatching { triggerList(st.project) }.getOrDefault(emptyList()) }
    LaunchedEffect(session, linking) { if (!linking) session?.links = faceLinks(st.project) }
    if (linking) FaceLinksDialog(st) { linking = false }

    val s = session
    val legs = shot?.body?.let { b -> b.size >= 87 && intArrayOf(23, 24, 27, 28).all { b[it * 3 + 2] > 0.5f } } == true
    val pair = s != null && s.people > 1
    val faceSeen = (shot?.face != null || body && legs) && (!pair || shot?.face2 != null || shot?.body2 != null)
    val rec = secs > 0f && s?.recording == true
    val status = when {
        problem != null -> problem!!
        !voiceOnly && !camOk && asked -> "ريشة تحتاج إذن الكاميرا حتى تشوف وجهك"
        voiceOnly && !micOk && asked -> "ريشة تحتاج إذن المايك حتى تسمعك"
        !voiceOnly && missing.isNotEmpty() -> "أول مرة: ينزل ${missing.joinToString(" و") { it.label }} (${missing.sumOf { it.bytes } / 1_000_000 + 1} ميگا) مرة وحدة، وبعدها يشتغل بدون نت"
        s == null -> "أجهز الشخصية…"
        saving -> "أكتب الحركة على الخط الزمني…"
        rec -> "دا يسجّل ${"%.1f".format(java.util.Locale.US, secs)} ث"
        voiceOnly -> if (mic?.meter?.works == true) "احچي، الفم يتبعك. من تجهز دوس تسجيل" else "احچي حتى أسمع صوتك"
        shot == null -> "أفتح الكاميرا…"
        !faceSeen && pair -> "أشوف واحد بس: وگفوا اثنينكم قدام الكاميرا، والي يسار الشاشة يحرك الشخصية الأولى"
        !faceSeen && shot?.hands?.isNotEmpty() == true -> "أشوف إيدك بس: ذراع الشخصية تتبعها. بيّن وجهك إذا تريده يتحرك هم"
        !faceSeen -> "ما أشوف وجهك: قرب شوية وخلي الضوة گدامك"
        !s.calibrated -> "باوع گدامك وأنت مرتاح، أعاير على وجهك…"
        body && !legs && take.pose -> "الوجه والإيدين تمام. ابتعد حتى تبين رجليك إذا تريد مشي ونط"
        else -> "تمام، حرك ${if (body) "جسمك كله" else "وجهك"}. من تجهز دوس تسجيل"
    }

    PerformLayout(
        voiceOnly = voiceOnly, status = status, bad = problem != null, recording = rec, count = count, saving = saving,
        canRecord = s != null && !saving && problem == null && (if (voiceOnly) micOk else faceSeen && s.calibrated),
        camera = {
            if (voiceOnly) VoiceStage(level) else CameraStage(shot)
            if (!voiceOnly && !camOk && asked || voiceOnly && !micOk && asked) Button({ runCatching { perms.launch(if (voiceOnly) arrayOf(Manifest.permission.RECORD_AUDIO) else arrayOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO)) }
                runCatching { if (!androidx.core.app.ActivityCompat.shouldShowRequestPermissionRationale(ctx as android.app.Activity, if (voiceOnly) Manifest.permission.RECORD_AUDIO else Manifest.permission.CAMERA)) ctx.startActivity(android.content.Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.parse("package:${ctx.packageName}"))) } }, Modifier.align(Alignment.Center)) { Text("اسمح") }
            else if (!voiceOnly && missing.isNotEmpty()) Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
                val p = loading
                if (p != null) { LinearProgressIndicator({ p }, Modifier.width(150.dp)); Text("${(p * 100).toInt()}٪", color = Color.White, fontSize = 12.sp) }
                else Button({
                    loading = 0f; problem = null
                    scope.launch {
                        val r = withContext(Dispatchers.IO) { runCatching { val all = missing.sumOf { it.bytes }.toFloat(); var done = 0f; missing.forEach { m -> m.download(ctx) { loading = (done + it * m.bytes) / all }; done += m.bytes } } }
                        loading = null; modelsRev++
                        r.onFailure { problem = "ما نزل: ${it.message ?: "شوف النت"}" }
                    }
                }) { Text("نزّل وابدي") }
            }
        },
        stage = { CharacterStage(s) },
        chips = {
            cast?.takeIf { it.size > 1 }?.forEach { (k, v) -> FilterChip(who == k, { if (!rec) picked = k }, { Text(v, fontSize = 11.sp) }) }
            if (!voiceOnly && (cast?.size ?: 0) > 1) {
                FilterChip(duo, { if (!rec) duo = !duo }, { Text("إحنا اثنين", fontSize = 11.sp) })
                if (duo && (cast?.size ?: 0) > 2) cast?.filter { it.first != who }?.forEach { (k, v) -> FilterChip(who2 == k, { if (!rec) picked2 = k }, { Text("الثاني: $v", fontSize = 11.sp) }) }
            }
            // أزرار تبديل وقت التسجيل: اضغط فيتبدل الرسم من هاللحظة
            if (rec) switches.forEach { sw -> sw.options.forEachIndexed { i, n -> AssistChip({ s?.trigger(sw.id, i); st.message = "${sw.name}: $n" }, { Text("${sw.name}: $n", fontSize = 11.sp) }) } }
            PerformSession.Zoom.entries.forEach { z -> FilterChip(s?.zoom == z, { s?.zoom = z; s?.kick() }, { Text(z.label, fontSize = 11.sp) }) }
            if (!voiceOnly) {
                FilterChip(body, { if (!rec) { body = !body } }, { Text("جسمي كله", fontSize = 11.sp) })
                if (body && limbs) FilterChip(fingers, { if (!rec) fingers = !fingers }, { Text("أصابعي", fontSize = 11.sp) })
                GAINS.forEach { (v, t) -> FilterChip(gain == v, { if (!rec) gain = v }, { Text(t, fontSize = 11.sp) }) }
                FilterChip(alone, { if (!rec) alone = !alone }, { Text("وحدي (عد 10)", fontSize = 11.sp) })
                Take.entries.forEach { t -> if (t == Take.All || body || !t.pose) FilterChip(take == t, { if (!rec) take = t }, { Text(t.label, fontSize = 11.sp) }) }
                FilterChip(sound, { if (!rec) sound = !sound }, { Text("سجّل صوتي ويا", fontSize = 11.sp) })
                AssistChip({ linking = true }, { Text("اربط الوجه بالعصي", fontSize = 11.sp) }, enabled = !rec)
                AssistChip(onVideo, { Text("من فيديو", fontSize = 11.sp) }, enabled = !rec)
                AssistChip({ s?.calibrate() }, { Text("عاير من جديد", fontSize = 11.sp) }, enabled = s != null && !rec)
                AssistChip({ front = !front }, { Text("اقلب الكاميرا", fontSize = 11.sp) }, enabled = !rec)
            }
        },
        onRecord = {
            if (rec) stopRecording(true) else if (count == 0) scope.launch {
                for (i in (if (alone) 10 else 3) downTo 1) { count = i; delay(800) }
                count = 0; session?.record()
            }
        },
        onRetry = { if (rec) stopRecording(false) }, onClose = close,
    )
}

/** بالضوة الضعيفة الكاميرات تنزل لـ10 صور بالثانية والحركة تتقطع: نطلب 30 وما تنزل عن 15-24 إذا الجهاز يدعم. */
@androidx.annotation.OptIn(androidx.camera.camera2.interop.ExperimentalCamera2Interop::class)
private fun steadyRate(p: ProcessCameraProvider, sel: CameraSelector, b: ImageAnalysis.Builder) = runCatching {
    val r = pickRate(p.getCameraInfo(sel).supportedFrameRateRanges.map { it.lower to it.upper }) ?: return@runCatching
    androidx.camera.camera2.interop.Camera2Interop.Extender(b).setCaptureRequestOption(android.hardware.camera2.CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, android.util.Range(r.first, r.second))
}

/** أحسن مدى سرعة: أعلى حد 30، وأعلى حد أدنى ما يتجاوز 24 (30 ثابتة تغمّق الصورة كلش). */
fun pickRate(all: List<Pair<Int, Int>>): Pair<Int, Int>? = all.filter { it.second == 30 && it.first in 12..24 }.maxByOrNull { it.first }

/** المبالغة الكرتونية. */
internal val GAINS = listOf(0.6f to "هادئ", 1f to "مثلك", 1.5f to "كرتوني", 2f to "كرتوني كلش")

/** عمر الصورة بالثواني: الكاميرات تختم الصورة بساعة من ثنتين حسب الجهاز، فناخذ المعقولة منهم. */
fun lagOf(stamp: Long, real: Long, up: Long): Float = listOf(real - stamp, up - stamp).filter { it in 0..500_000_000L }.minOrNull()?.let { it / 1e9f } ?: 0f

/** ترتيب الشاشة: يسار أنت، يمين الشخصية (بأي لغة)، وجوه الأزرار. */
@Composable
fun PerformLayout(
    voiceOnly: Boolean, status: String, bad: Boolean, recording: Boolean, count: Int, saving: Boolean, canRecord: Boolean,
    camera: @Composable BoxScope.() -> Unit, stage: @Composable BoxScope.() -> Unit, chips: @Composable RowScope.() -> Unit,
    onRecord: () -> Unit, onRetry: () -> Unit, onClose: () -> Unit,
) = DarkPanel {
    Column(Modifier.fillMaxSize().background(Pro.Bg).safeDrawingPadding()) {
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Row(Modifier.weight(1f).fillMaxWidth().padding(6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val edge = Modifier.fillMaxHeight().clip(RoundedCornerShape(14.dp)).border(if (recording) 3.dp else 1.dp, if (recording) Brand.RoosterRed else Pro.Line, RoundedCornerShape(14.dp)).background(Pro.Stage)
                Box(edge.weight(if (voiceOnly) 0.55f else 0.85f)) { camera(); Tag(if (voiceOnly) "صوتك" else "أنت", Alignment.TopStart) }
                Box(edge.weight(1f)) {
                    stage(); Tag("الشخصية", Alignment.TopEnd)
                    if (count > 0) Text("$count", Modifier.align(Alignment.Center), color = Color.White, fontSize = 96.sp, fontWeight = FontWeight.Black,
                        style = LocalTextStyle.current.copy(shadow = androidx.compose.ui.graphics.Shadow(Color.Black, blurRadius = 24f)))
                    if (saving) CircularProgressIndicator(Modifier.align(Alignment.Center))
                }
            }
        }
        Text(status, Modifier.fillMaxWidth().padding(horizontal = 12.dp), color = if (bad) Color(0xFFFF8A80) else Pro.Text, fontSize = 13.sp, textAlign = TextAlign.Center, maxLines = 2)
        Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TextButton(onClose) { Text("إغلاق") }
            Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically, content = chips)
            if (recording) TextButton(onRetry) { Text("ارميه وأعيد", color = Color(0xFFFF8A80)) }
            Button(onRecord, enabled = recording || canRecord, colors = ButtonDefaults.buttonColors(containerColor = Brand.RoosterRed, contentColor = Color.White)) {
                Box(Modifier.size(12.dp).clip(if (recording) RoundedCornerShape(2.dp) else CircleShape).background(Color.White)); Spacer(Modifier.width(8.dp))
                Text(if (recording) "وگف واحفظ" else "تسجيل", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun BoxScope.Tag(text: String, at: Alignment) = Text(text, Modifier.align(at).padding(8.dp).clip(RoundedCornerShape(8.dp)).background(Color(0x99000000)).padding(horizontal = 8.dp, vertical = 2.dp), color = Color.White, fontSize = 11.sp)

@Composable
private fun BoxScope.CharacterStage(s: PerformSession?) {
    if (s == null) return
    Canvas(Modifier.fillMaxSize().onSizeChanged { s.size(it.width, it.height) }) {
        val b = s.stage ?: return@Canvas
        drawImage(b.asImageBitmap(), dstOffset = IntOffset.Zero, dstSize = IntSize(size.width.toInt(), size.height.toInt()))
    }
}

/** خطوط الوجه الي نرسمها فوگ صورتك (أرقام نقاط نموذج الوجه): العينين، الحاجبين، الشفايف، الإطار. */
private val LINES = listOf(
    intArrayOf(33, 160, 158, 133, 153, 144, 33), intArrayOf(362, 385, 387, 263, 373, 380, 362),
    intArrayOf(70, 63, 105, 66, 107), intArrayOf(336, 296, 334, 293, 300),
    intArrayOf(61, 40, 37, 0, 267, 270, 291, 321, 314, 17, 84, 91, 61), intArrayOf(78, 81, 13, 311, 308, 402, 14, 178, 78),
    intArrayOf(10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288, 397, 365, 379, 378, 400, 377, 152, 148, 176, 149, 150, 136, 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109, 10),
)
private val ARMS = listOf(intArrayOf(15, 13, 11, 12, 14, 16), intArrayOf(11, 23, 24, 12), intArrayOf(23, 25, 27, 31), intArrayOf(24, 26, 28, 32))

private val FINGERS = listOf(intArrayOf(0, 1, 2, 3, 4), intArrayOf(0, 5, 6, 7, 8), intArrayOf(9, 10, 11, 12), intArrayOf(13, 14, 15, 16), intArrayOf(0, 17, 18, 19, 20), intArrayOf(5, 9, 13, 17))

/** الصورة كاملة بدون تقريب (للفيديو). */
@Composable
fun FitStage(shot: CamShot) = CameraStage(shot, fit = true)

@Composable
fun CameraStage(shot: CamShot?, fit: Boolean = false) {
    // نص وجهك (بنسبة الصورة)، يتحرك بنعومة حتى الصورة ما ترجف
    val mid = remember { floatArrayOf(-1f, 0f) }
    Canvas(Modifier.fillMaxSize()) {
        val c = shot ?: return@Canvas
        val iw = c.bmp.width.toFloat(); val ih = c.bmp.height.toFloat()
        val k = if (fit) min(size.width / iw, size.height / ih) else max(size.width / iw, size.height / ih)
        if (!fit && c.face2 == null) c.face?.let { f ->
            var x0 = 1f; var x1 = 0f; var y0 = 1f; var y1 = 0f
            for (i in 0 until f.size / 2) { x0 = min(x0, f[i * 2]); x1 = max(x1, f[i * 2]); y0 = min(y0, f[i * 2 + 1]); y1 = max(y1, f[i * 2 + 1]) }
            val x = 1 - (x0 + x1) / 2; val y = (y0 + y1) / 2; val e = if (mid[0] < 0) 1f else 0.08f
            mid[0] += (x - mid[0]) * e; mid[1] += (y - mid[1]) * e
        }
        val ox = if (mid[0] < 0) (size.width - iw * k) / 2 else (size.width / 2 - mid[0] * iw * k).coerceIn(size.width - iw * k, 0f)
        val oy = if (mid[0] < 0) (size.height - ih * k) / 2 else (size.height * 0.45f - mid[1] * ih * k).coerceIn(size.height - ih * k, 0f)
        withTransform({ clipRect() }) {
            drawImage(c.bmp.asImageBitmap(), dstOffset = IntOffset(ox.toInt(), oy.toInt()), dstSize = IntSize((iw * k).toInt(), (ih * k).toInt()))
            // النقاط من الصورة الأصلية، والعرض مراية
            fun at(x: Float, y: Float) = Offset(ox + (1 - x) * iw * k, oy + y * ih * k)
            for ((face, tint) in listOf(c.face to TINT, c.face2 to TINT2)) face?.let { f -> LINES.forEachIndexed { n, l -> line(l, if (n == 6) 0x55 else 0xDD, 2.dp.toPx(), tint) { i -> if (i * 2 + 1 < f.size) at(f[i * 2], f[i * 2 + 1]) else null } } }
            c.hands.forEach { h -> FINGERS.forEach { l -> line(l, 0xDD, 2.dp.toPx()) { i -> if (i * 3 + 1 < h.size) at(h[i * 3], h[i * 3 + 1]) else null } } }
            for ((body, tint) in listOf(c.body to TINT, c.body2 to TINT2)) body?.let { b -> ARMS.forEach { l -> line(l, 0xDD, 3.dp.toPx(), tint) { i -> if (i * 3 + 2 < b.size && seen(b, i)) at(b[i * 3], b[i * 3 + 1]) else null } } }
        }
    }
}
private val TINT = Color(0xFF35E0C8); private val TINT2 = Color(0xFFFFB03A)
private fun DrawScope.line(l: IntArray, alpha: Int, w: Float, tint: Color = TINT, at: (Int) -> Offset?) {
    for (i in 1 until l.size) { val a = at(l[i - 1]) ?: continue; val b = at(l[i]) ?: continue; drawLine(tint.copy(alpha = alpha / 255f), a, b, w, androidx.compose.ui.graphics.StrokeCap.Round) }
}

/** بدل الكاميرا: موجة صوتك وشكل الفم. */
@Composable
fun VoiceStage(level: FloatArray) {
    Canvas(Modifier.fillMaxSize().padding(20.dp)) {
        val r = min(size.width, size.height) * 0.36f; val c = Offset(size.width / 2, size.height / 2)
        drawCircle(Color(0x3316B8C8), r * (0.7f + level[0] * 0.6f), c); drawCircle(Color(0x5516B8C8), r * (0.55f + level[0] * 0.35f), c)
        val w = r * (0.35f + 0.45f * level[1]); val h = r * (0.04f + 0.5f * level[0])
        drawOval(Color(0xFFB3202C), Offset(c.x - w, c.y - h), androidx.compose.ui.geometry.Size(w * 2, h * 2))
        drawOval(Color.White, Offset(c.x - w, c.y - h), androidx.compose.ui.geometry.Size(w * 2, h * 2), style = androidx.compose.ui.graphics.drawscope.Stroke(4f))
    }
}

/** صور الكاميرا نعيد استعمالها بدل ما ننشئ صورة جديدة كل إطار (الذاكرة تبقى ثابتة). */
class ShotPool {
    private var up: Bitmap? = null
    private val out = arrayOfNulls<Bitmap>(3); private var n = 0
    private val m = Matrix(); private val paint = android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)
    fun upright(src: Bitmap, deg: Int): Bitmap {
        if (deg % 360 == 0) return src
        val side = deg % 180 != 0
        val w = if (side) src.height else src.width; val h = if (side) src.width else src.height
        val b = up?.takeIf { it.width == w && it.height == h } ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { up = it }
        m.reset(); m.postTranslate(-src.width / 2f, -src.height / 2f); m.postRotate(deg.toFloat()); m.postTranslate(w / 2f, h / 2f)
        android.graphics.Canvas(b).drawBitmap(src, m, paint); return b
    }
    /** نسخة للعرض (أصغر)، مراية. */
    fun mirror(src: Bitmap, @Suppress("UNUSED_PARAMETER") front: Boolean): Bitmap {
        n = (n + 1) % 3
        val b = out[n]?.takeIf { it.width == src.width && it.height == src.height } ?: Bitmap.createBitmap(src.width, src.height, Bitmap.Config.ARGB_8888).also { out[n] = it }
        m.reset(); m.setScale(-1f, 1f); m.postTranslate(src.width.toFloat(), 0f)
        android.graphics.Canvas(b).drawBitmap(src, m, paint); return b
    }
}
