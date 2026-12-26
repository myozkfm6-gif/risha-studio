package com.risha.studio.film

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.net.Uri
import androidx.compose.runtime.*
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioMix
import kotlinx.coroutines.*
import org.json.JSONArray
import java.io.File
import kotlin.math.max
import kotlin.math.min

/** حالة المحرر: الفيلم، التراجع، المؤشر، التشغيل. الرسم كله بخيط لوحده، فاللمس يبقى سلس حتى لو المشهد ثقيل. */
@Stable
class FilmState(val ctx: Context, val file: File, private val scope: CoroutineScope) {
    var film by mutableStateOf(Films.load(file)); private set
    var sel by mutableStateOf<Long?>(null)
    var head by mutableFloatStateOf(0f); private set
    var playing by mutableStateOf(false); private set
    var note by mutableStateOf<String?>(null)
    var image by mutableStateOf<Bitmap?>(null, neverEqualPolicy()); private set
    val undo = mutableStateListOf<Film>(); val redo = mutableStateListOf<Film>()
    val clip get() = sel?.let { film.clip(it) }
    val now get() = head.toInt()

    // ── التعديل والتراجع ──
    private var hold: Film? = null
    private var hash = 0
    fun change(f: Film) { if (f == film) return; if (hold == null) push(film); film = f; if (sel != null && f.clip(sel!!) == null) sel = null; after() }
    fun edit(f: (Clip) -> Clip) { val id = sel ?: return; if (film.trackOf(id)?.lock == true) { note = "المسار مقفول"; return }; change(film.edit(id, f)) }
    /** سحب كامل = خطوة تراجع وحدة. */
    fun grab() { if (hold == null) hold = film }
    fun drop() { val h = hold ?: return; hold = null; if (h != film) push(h) }
    fun held() = hold
    private fun push(f: Film) { undo += f; if (undo.size > 80) undo.removeAt(0); redo.clear() }
    fun back() { if (undo.isEmpty()) return; redo += film; film = undo.removeAt(undo.lastIndex); if (sel != null && film.clip(sel!!) == null) sel = null; after() }
    fun forward() { if (redo.isEmpty()) return; undo += film; film = redo.removeAt(redo.lastIndex); after() }
    private var saver: Job? = null
    private fun after() { seek(head.coerceIn(0f, max(0, film.len).toFloat())); saver?.cancel(); val f = film; saver = scope.launch(Dispatchers.IO) { delay(400); Films.save(file, f) } }
    fun saveNow() { saver?.cancel(); runCatching { Films.save(file, film) } }

    // ── المعاينة ──
    private val render = FilmRender(ctx)
    private val lane = Dispatchers.Default.limitedParallelism(1)
    private val wake = kotlinx.coroutines.channels.Channel<Unit>(kotlinx.coroutines.channels.Channel.CONFLATED)
    private val low = (ctx.getSystemService(Context.ACTIVITY_SERVICE) as android.app.ActivityManager).let { it.isLowRamDevice || it.memoryClass < 160 }
    @Volatile var renderMs = 0f; private set
    private val painter = scope.launch(lane) {
        val pool = ArrayDeque<Bitmap>()
        for (x in wake) {
            val f = film; val side = if (low) 540 else if (playing) 720 else 1080; val k = min(1f, side / max(f.w, f.h).toFloat()); val w = (f.w * k).toInt(); val h = (f.h * k).toInt()
            // ثلاث صور تدور: وحدة معروضة ووحدة تنرسم، فما يبين رسم ناقص أبداً
            val b = pool.firstOrNull { it.width == w && it.height == h && it !== image && pool.indexOf(it) == 0 }?.also { pool.removeFirst() } ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val t = System.nanoTime(); runCatching { render.draw(Canvas(b), f, head, w, h) }; renderMs = (System.nanoTime() - t) / 1e6f
            pool.addLast(b); while (pool.size > 3) pool.removeFirst()
            withContext(Dispatchers.Main.immediate) { image = b }
        }
    }
    fun paint() { wake.trySend(Unit) }
    fun seek(f: Float) { head = f.coerceIn(0f, film.len.toFloat()); paint() }

    // ── التشغيل: الصوت هو الساعة، فالصورة ما تتأخر عنه ──
    private var player: Job? = null
    private val sound = FilmAudio(ctx)
    private var mixed: Pair<List<Track>, ShortArray>? = null
    fun toggle() { if (playing) stop() else play() }
    fun stop() { player?.cancel(); player = null; playing = false; paint() }
    fun play() {
        if (film.len == 0) return; if (head >= film.len - 1) seek(0f); playing = true
        player = scope.launch {
            val f = film; val pcm = mixed?.takeIf { it.first == f.tracks }?.second ?: withContext(Dispatchers.IO) { runCatching { sound.mix(f) }.getOrDefault(ShortArray(0)) }.also { mixed = f.tracks to it }
            val loud = pcm.any { it.toInt() != 0 }; val from = (head / f.fps * AudioMix.RATE).toInt(); val h0 = head; var at: AudioTrack? = null
            try {
                if (loud) at = runCatching { AudioTrack.Builder().setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build())
                    .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(AudioMix.RATE).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                    .setBufferSizeInBytes(max(AudioTrack.getMinBufferSize(AudioMix.RATE, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT) * 2, 16384)).build() }.getOrNull()
                val a = at; if (a != null) { a.play(); launch(Dispatchers.IO) { var p = from; while (isActive && p < pcm.size) { val n = a.write(pcm, p, min(4096, pcm.size - p)); if (n <= 0) break; p += n } } }
                val t0 = System.nanoTime(); var base = 0f
                while (isActive) {
                    withFrameNanos { }
                    val wall = (System.nanoTime() - t0) / 1e9f; val s = a?.playbackHeadPosition?.div(AudioMix.RATE.toFloat())
                    // بنهاية الصوت (أو قبل ما يبدي) نمشي على ساعة الجهاز
                    val t = if (s != null && s > 0f && from + s * AudioMix.RATE < pcm.size - 2000) { base = s - wall; s } else wall + base
                    head = h0 + max(0f, t) * f.fps; if (head >= f.len) { head = f.len.toFloat(); break }; paint()
                }
            } finally { at?.let { runCatching { it.pause(); it.flush() }; it.release() }; playing = false; paint() }
        }
    }

    // ── الإضافة ──
    private fun put(c: Clip, above: Boolean = false, under: Boolean = false) { val at = if (film.len == 0) 0 else now; val (f, id) = if (under) film.addUnder(c, at) else film.add(c, at, above); change(f); sel = id; seek(at.toFloat() + if (c.kind == "title") 12 else 0) }
    fun addTitle(text: String, s: TitleStyle = TitleStyle(), y: Float = 0f) = put(Clip(0, "title", text, len = film.fps * 3, text = text, style = s, y = Chan(y)), true)
    fun addColor(c: Int) = put(Clip(0, "color", "لون", len = film.fps * 3, color = c), under = true)
    /** شخصية أو مشهد من المشاريع: clear = بدون خلفية، والطبقات الي شكلها خلفية تنخفي وحدها. */
    suspend fun addScene(name: String, path: String, clear: Boolean) = withContext(Dispatchers.IO) { runCatching {
        val p = Project.open(File(path)).first; try { val s = p.summary; val sec = s.frames / s.fps.toFloat()
            frame(p, Clip(0, "scene", name, path, len = max(1, (sec * film.fps).toInt()), srcSec = sec, clear = clear, hide = if (clear) backs(p) else emptyList()), film) } finally { p.close() } } }
        .onSuccess { put(it, clear) }.onFailure { note = "ما انفتح المشروع: ${it.message}" }
    suspend fun addMedia(uri: Uri, kind: String) {
        val r = withContext(Dispatchers.IO) { runCatching {
            val name = com.risha.studio.home.displayName(ctx, uri) ?: kind
            // الفيديو يبقى مكانه (إذن دائم) حتى ما ياخذ مساحة مرتين؛ الصورة والصوت ينّسخون لملفات الفيلم
            val kept = kind == "video" && runCatching { ctx.contentResolver.takePersistableUriPermission(uri, android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION) }.isSuccess
            val path = if (kept) uri.toString() else File(Films.media(ctx), "${System.currentTimeMillis()}_${name.takeLast(40).replace('/', '_')}").also { o -> ctx.contentResolver.openInputStream(uri)!!.use { i -> o.outputStream().use { i.copyTo(it) } } }.path
            when (kind) {
                "video" -> VideoReader(ctx, path).use { v -> check(v.seconds > 0f) { "ما كدرت أقرا هالفيديو" }; Clip(0, "video", name, path, len = max(1, (v.seconds * film.fps).toInt()), srcSec = v.seconds) }
                "audio" -> Clip(0, "audio", name, path).let { c -> val n = sound.source(c).size / AudioMix.RATE.toFloat(); check(n > 0f) { "الملف ما بيه صوت" }; c.copy(len = max(1, (n * film.fps).toInt()), srcSec = n) }
                else -> { checkNotNull(FilmRender.decode(ctx, path, 256)) { "الصورة ما انقرت" }; Clip(0, "image", name, path, len = film.fps * 4) }
            } } }
        r.onSuccess { put(it, kind == "image" && film.tracks.any { t -> !t.audio && t.at(now) != null }) }.onFailure { note = "ما انضاف الملف: ${it.message}" }
    }
    fun layersOf(c: Clip): List<Pair<Long, String>> = runCatching { val p = Project.open(File(c.path)).first; try { p.summary.layers.asReversed().map { it.id to it.name } } finally { p.close() } }.getOrDefault(emptyList())

    // ── صور المقاطع وموجة الصوت على الخط الزمني ──
    val strips = mutableStateMapOf<String, Bitmap>(); val waves = mutableStateMapOf<String, FloatArray>(); private val asked = HashSet<String>()
    fun look(c: Clip) {
        if (c.kind == "audio" || c.kind == "title" || c.kind == "color") { if (c.kind == "audio" && asked.add("w" + c.path)) scope.launch(Dispatchers.IO) { val e = AudioMix.envelope(sound.source(c), 24, 0f); withContext(Dispatchers.Main) { waves[c.path] = e } }; return }
        val k = "${c.path}${c.clear}"; if (!asked.add(k)) return
        scope.launch(lane) { runCatching { val w = 128; val h = (128f * film.h / film.w).toInt().coerceIn(40, 228); val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val solo = Film("t", film.w, film.h, film.fps, listOf(Track(1, false, listOf(c.copy(start = 0, trans = "cut", fadeIn = 0, x = if (c.clear) c.x else Chan(0f), y = if (c.clear) c.y else Chan(0f), scale = if (c.clear) c.scale else Chan(1f), rot = Chan(0f), alpha = Chan(1f))))), 0xFF2A3644.toInt())
            render.draw(Canvas(b), solo, min(6f, c.len / 2f), w, h); withContext(Dispatchers.Main) { strips[k] = b } } }
    }
    fun strip(c: Clip) = strips["${c.path}${c.clear}"]
    fun close() { stop(); saveNow(); painter.cancel(); scope.launch(NonCancellable + Dispatchers.Default) { render.close() } }

    companion object {
        private val word = Regex("خلفي|سماء|سما\\b|أرض|ارض|مشهد|غيوم|background|\\bbg\\b|\\bsky\\b|ground|backdrop|scenery|shadow bg", RegexOption.IGNORE_CASE)
        /** الشخصية الشفافة تنحط بنص الشاشة وبحجم واضح، مو صغيرة بزاوية مشهدها الأصلي. */
        fun frame(p: Project, c: Clip, f: Film): Clip { if (!c.clear) return c; val s = p.summary
            val (x0, y0, x1, y1) = box(p, s.layers.filter { it.visible && it.id !in c.hide }.map { it.id }) ?: return c
            val fit = min(f.w / s.width.toDouble(), f.h / s.height.toDouble()); val z = min(f.w * 0.8 / ((x1 - x0) * fit), f.h * 0.82 / ((y1 - y0) * fit)).coerceIn(0.2, 6.0)
            return c.copy(scale = Chan(z.toFloat()), x = Chan((-((x0 + x1) / 2 - s.width / 2.0) * fit * z / f.w).toFloat()), y = Chan((-((y0 + y1) / 2 - s.height / 2.0) * fit * z / f.h).toFloat())) }
        /** حدود الرسم الفعلي (خطوط وصور وعظام) أول إطار. */
        private fun box(p: Project, l: List<Long>): DoubleArray? { val a = p.castList(0f, l.toLongArray()); return if (a.size > 5 && a[2] - a[0] > 2 && a[3] - a[1] > 2) DoubleArray(4) { a[it].toDouble() } else null }
        /** طبقات الخلفية: اسمها خلفية، أو تغطي اللوحة كلها وما مربوطة بأي عظمة. */
        fun backs(p: Project): List<Long> { val s = p.summary
            return s.layers.filter { l -> if (!l.visible) return@filter false; if (word.containsMatchIn(l.name) && l.bone == null) return@filter true
                if (l.bone != null || l.parents.isNotEmpty()) return@filter false
                val b = box(p, listOf(l.id)) ?: return@filter false
                b[0] <= s.width * 0.02 && b[1] <= s.height * 0.02 && b[2] >= s.width * 0.98 && b[3] >= s.height * 0.98 }.map { it.id } }
    }
}
