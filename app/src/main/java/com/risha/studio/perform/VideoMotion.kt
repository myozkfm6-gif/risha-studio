package com.risha.studio.perform

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Dialog
import com.risha.studio.workspace.Mode
import com.risha.studio.workspace.WorkState
import com.risha.studio.workspace.sceneCharacters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** إطارات فيديو مصغرة بوقتها. الفيديو ما ينفك كله بالذاكرة: صورة صورة. */
class VideoFrames(ctx: android.content.Context, uri: Uri) : AutoCloseable {
    private val r = MediaMetadataRetriever().apply { setDataSource(ctx, uri) }
    private fun meta(k: Int) = r.extractMetadata(k)?.toLongOrNull() ?: 0L
    val seconds = meta(MediaMetadataRetriever.METADATA_KEY_DURATION) / 1000f
    private val side = meta(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION) % 180 != 0L
    private val vw = meta(if (side) MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT else MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH).toInt()
    private val vh = meta(if (side) MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH else MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT).toInt()
    init { if (seconds <= 0f || vw <= 0 || vh <= 0) { r.release(); error("ما كدرت أقرا هالفيديو") } }
    fun at(sec: Float): Bitmap? {
        val us = (sec * 1_000_000).toLong(); val k = minOf(1f, 640f / maxOf(vw, vh))
        return if (android.os.Build.VERSION.SDK_INT >= 27) r.getScaledFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST, (vw * k).toInt().coerceAtLeast(16), (vh * k).toInt().coerceAtLeast(16))
        else r.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST)
    }
    override fun close() { runCatching { r.release() } }
}

/** يقلب الصورة حتى يسار الفيديو يصير يسار الشخصية (المحرك يعامل القراءات كمراية). */
private fun flip(src: Bitmap): Bitmap = Bitmap.createBitmap(src.width, src.height, Bitmap.Config.ARGB_8888).also { Canvas(it).drawBitmap(src, Matrix().apply { setScale(-1f, 1f); postTranslate(src.width.toFloat(), 0f) }, Paint(Paint.FILTER_BITMAP_FLAG)) }

/** ينقل حركة إنسان من فيديو للشخصية: نفس قارئ الكاميرا، بس على مهله وكل الإطارات. */
@Composable
fun VideoMotionScreen(st: WorkState, onClose: () -> Unit) {
    val ctx = LocalContext.current; val scope = rememberCoroutineScope()
    var uri by remember { mutableStateOf<Uri?>(null) }
    var length by remember { mutableFloatStateOf(0f) }
    var range by remember { mutableStateOf(0f..0f) }
    var take by remember { mutableStateOf(Take.All) }
    var mirror by remember { mutableStateOf(false) }
    var sound by remember { mutableStateOf(true) }
    var gain by remember { mutableFloatStateOf(1f) }
    var who by remember { mutableStateOf<String?>(null) }
    val cast by produceState<List<Pair<String, String>>>(emptyList()) { value = withContext(Dispatchers.Default) { sceneCharacters(st.project) } }
    var shot by remember { mutableStateOf<CamShot?>(null) }
    var progress by remember { mutableStateOf<Float?>(null) }
    var stage by remember { mutableStateOf("") }
    var note by remember { mutableStateOf(if (Tracker.supported) "اختار فيديو بيه إنسان واحد (أو إيد بس). الأحسن جسمه كامل بالصورة والكاميرا ثابتة." else "هالجهاز ما يدعم قراءة الجسم (يحتاج أندرويد 9 وفوگ).") }
    var job by remember { mutableStateOf<Job?>(null) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u ->
        if (u != null) scope.launch {
            withContext(Dispatchers.IO) { runCatching { VideoFrames(ctx, u).use { v -> v.seconds to v.at(0f) } } }.onSuccess { (sec, b) ->
                uri = u; length = sec; range = 0f..minOf(sec, 20f); note = "الفيديو ${"%.1f".format(java.util.Locale.US, sec)} ثانية. اختار الجزء واضغط «انقل الحركة»."
                shot = b?.let { CamShot(it, null, null) }
            }.onFailure { note = it.message ?: "ما كدرت أقرا هالفيديو" }
        }
    }
    fun run() {
        val u = uri ?: return
        val from = st.frame; val a = range.start; val b = range.endInclusive
        progress = 0f
        job = scope.launch {
            val out = withContext(Dispatchers.Default) {
                runCatching {
                    // الشخصية إلها ذراع أو أصابع؟ نقرا الكف هم: فيديو بيه إيد بس يحرك الذراع
                    val hands = take != Take.Face && runCatching {
                        val r = st.project.query("perform_start", obj("frame" to from, "body" to true).apply { who?.let { put("who", it) } }) as JSONObject
                        r.getJSONArray("parts").toString().let { "fingers" in it || "arms" in it }
                    }.getOrDefault(false).also { runCatching { st.project.query("perform_stop", JSONObject()) } }
                    val need = listOfNotNull(Model.Hand.takeIf { hands }, Model.Face.takeIf { take != Take.Body }, Model.Pose.takeIf { take != Take.Face }).filter { !it.ready(ctx) }
                    need.forEach { m -> stage = "أنزل ${m.label} (مرة وحدة)…"; m.download(ctx) { progress = it } }
                    stage = "أقرا الحركة من الفيديو…"
                    val samples = JSONArray(); var seen = 0; var alone = 0; var n = 0; val step = 1f / 15f
                    Tracker(ctx, take != Take.Face, take != Take.Body, everyFrame = true, wantHands = hands).use { tr -> VideoFrames(ctx, u).use { v ->
                        var t = a
                        while (t <= b && isActive) {
                            val img = v.at(t)
                            if (img != null) {
                                val feed = if (mirror) img.copy(Bitmap.Config.ARGB_8888, false) else flip(img)
                                val r = tr.read(feed, t - a, ((t - a) * 1000).toLong())
                                n++; if (r.json.has("shapes") || r.json.has("pose") || r.hands.isNotEmpty()) { seen++; if (!r.json.has("shapes") && !r.json.has("pose")) alone++; samples.put(r.json) }
                                // العرض يقلب النقاط؛ إذا الصورة انقلبت للقراءة فالأصلية هي مرايتها
                                shot = CamShot(if (mirror) flip(img) else img, r.face, r.body, r.hands)
                            }
                            t += step; progress = ((t - a) / (b - a).coerceAtLeast(0.1f)).coerceIn(0f, 1f)
                        }
                    } }
                    if (!isActive) return@runCatching null
                    if (seen < 4) error(if (hands || take == Take.Face) "ما لگيت وجه ولا جسم ولا إيد واضحة بهالجزء من الفيديو. جرب جزء ثاني أو إضاءة أقوى" else "ما لگيت وجه ولا جسم واضح، وهالشخصية ما بيها ذراع حتى تتبع الإيد")
                    stage = "أكتب الحركة على الشخصية…"
                    val args = obj("from" to from, "body" to (take != Take.Face), "gain" to gain).put("samples", samples)
                    who?.let { args.put("who", it) }; take.only?.let { args.put("only", JSONArray(it)) }
                    // صوت الفيديو لنفس الجزء؛ فيديو بدون صوت (أو صيغة غريبة) ما يوگف الحركة
                    val audio = if (sound) runCatching { com.risha.studio.export.AudioMix.decodePart(ctx, u, a, b) }.getOrNull()?.takeIf { it.any { x -> x > 200 || x < -200 } } else null
                    st.project.begin()
                    val r = try { (st.project.call("perform_write", args) as JSONObject).also { if (audio != null) com.risha.studio.export.AudioMix.add(st.project, "صوت الفيديو", "audio/wav", VoiceMeter.wav(audio, audio.size, com.risha.studio.export.AudioMix.RATE), from.toFloat()) }.also { st.project.commit() } } catch (e: Throwable) { runCatching { st.project.rollback() }; throw e }
                    if (alone > seen / 2) r.put("hand", true)
                    Triple(r, seen, n)
                }
            }
            progress = null
            out.onSuccess { o -> if (o != null) {
                st.mode = Mode.Animate; st.frame = from; if (sound) st.audioRev++
                st.message = (if (o.first.optBoolean("hand")) "الفيديو بيه إيد بس، فنقلت حركتها لذراع الشخصية. " else "") + "انتقلت الحركة: ${o.first.optInt("keys")} مفتاح من الإطار ${from + 1} إلى ${o.first.optInt("to") + 1}" + if (o.second < o.third * 0.8f) " (بـ${o.third - o.second} لقطة ما بيّن بيها شي)" else ""
                onClose()
            } }.onFailure { note = "ما كملت: ${it.message}" }
        }
    }
    VideoMotionPanel(uri != null, note, progress, stage, shot, length, range, { range = it }, take, { take = it }, mirror, { mirror = it }, cast, who ?: cast.firstOrNull()?.first, { who = it },
        onPick = { runCatching { pick.launch("video/*") }.onFailure { note = "ماكو تطبيق يختار فيديو" } }, onRun = ::run, onStop = { job?.cancel(); progress = null }, onClose = { job?.cancel(); onClose() }, gain = gain, onGain = { gain = it }, sound = sound, onSound = { sound = it })
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VideoMotionPanel(
    ready: Boolean, note: String, progress: Float?, stage: String, shot: CamShot?, length: Float, range: ClosedFloatingPointRange<Float>, onRange: (ClosedFloatingPointRange<Float>) -> Unit,
    take: Take, onTake: (Take) -> Unit, mirror: Boolean, onMirror: (Boolean) -> Unit, cast: List<Pair<String, String>>, who: String?, onWho: (String) -> Unit,
    onPick: () -> Unit, onRun: () -> Unit, onStop: () -> Unit, onClose: () -> Unit, gain: Float = 1f, onGain: (Float) -> Unit = {}, sound: Boolean = true, onSound: (Boolean) -> Unit = {},
) = Dialog({ if (progress == null) onClose() }) {
    Surface(shape = RoundedCornerShape(18.dp)) { Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("حركة من فيديو", fontWeight = FontWeight.Bold, fontSize = 17.sp)
        if (shot != null) Box(Modifier.fillMaxWidth().height(170.dp).clip(RoundedCornerShape(12.dp)).background(androidx.compose.ui.graphics.Color.Black)) { FitStage(shot) }
        Text(if (progress != null) stage else note, fontSize = 13.sp)
        if (progress != null) LinearProgressIndicator({ progress }, Modifier.fillMaxWidth())
        else if (ready) {
            Text("من ${"%.1f".format(java.util.Locale.US, range.start)} إلى ${"%.1f".format(java.util.Locale.US, range.endInclusive)} ثانية", fontSize = 12.sp, color = Brand.Muted)
            // منزلقين منفصلين: أوضح للإصبع، وRangeSlider يعيد القياس بلا نهاية داخل نافذة
            val end = length.coerceAtLeast(0.1f)
            listOf(true, false).forEach { first -> Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Text(if (first) "البداية" else "النهاية", Modifier.width(54.dp), fontSize = 11.sp)
                Slider(if (first) range.start else range.endInclusive, { v -> onRange(if (first) v.coerceAtMost(end - 0.1f).let { it..range.endInclusive.coerceIn(it + 0.1f, minOf(end, it + 60f).coerceAtLeast(it + 0.1f)) } else v.coerceAtLeast(0.1f).let { minOf(range.start, it - 0.1f).coerceAtLeast(it - 60f).coerceAtLeast(0f)..it }) }, Modifier.weight(1f).height(32.dp), valueRange = 0f..end)
            } }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Take.entries.forEach { t -> FilterChip(take == t, { onTake(t) }, { Text(if (t == Take.All) "الوجه والجسم" else t.label, fontSize = 11.sp) }) }
                FilterChip(mirror, { onMirror(!mirror) }, { Text("اعكس الجهة", fontSize = 11.sp) })
                FilterChip(sound, { onSound(!sound) }, { Text("ويا صوت الفيديو", fontSize = 11.sp) })
                GAINS.forEach { (v, t) -> FilterChip(gain == v, { onGain(v) }, { Text(t, fontSize = 11.sp) }) }
            }
            if (cast.size > 1) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { cast.forEach { (k, v) -> FilterChip(who == k, { onWho(k) }, { Text(v, fontSize = 11.sp) }) } }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (progress != null) TextButton(onStop) { Text("وگف") }
            else {
                if (ready) Button(onRun) { Text("انقل الحركة") }
                if (Tracker.supported || ready) OutlinedButton(onPick) { Text(if (ready) "فيديو ثاني" else "اختار فيديو") }
                TextButton(onClose) { Text("إغلاق") }
            }
        }
    } }
}
