package com.risha.studio.learn

import android.graphics.SurfaceTexture
import android.media.MediaPlayer
import android.view.Surface
import android.view.TextureView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.risha.studio.ui.*
import com.risha.studio.ui.Icon
import com.risha.studio.ui.Text
import kotlinx.coroutines.delay
import org.json.JSONArray

data class Chapter(val at: Float, val title: String, val text: String)

object LessonVideo {
    const val FILE = "lesson/fox.mp4"
    fun chapters(ctx: android.content.Context): List<Chapter> = runCatching {
        val a = JSONArray(ctx.assets.open("lesson/chapters.json").bufferedReader().readText())
        (0 until a.length()).map { a.getJSONObject(it).let { o -> Chapter(o.getDouble("at").toFloat(), o.getString("title"), o.optString("text")) } }
    }.getOrDefault(emptyList())
    fun time(s: Float) = "%d:%02d".format(java.util.Locale.US, s.toInt() / 60, s.toInt() % 60)
}

/** مشغّل الدرس: الفيديو من داخل التطبيق (بدون إنترنت)، ويوكف وحده من يطلع المستخدم. */
@Stable
class LessonPlayer(private val ctx: android.content.Context) : TextureView.SurfaceTextureListener {
    var playing by mutableStateOf(false); private set
    var pos by mutableFloatStateOf(0f)
    var length by mutableFloatStateOf(1f); private set
    var error by mutableStateOf<String?>(null); private set
    var started by mutableStateOf(false); private set
    private var want = false
    private var mp: MediaPlayer? = null
    private var ready = false

    override fun onSurfaceTextureAvailable(t: SurfaceTexture, w: Int, h: Int) {
        val at = pos
        runCatching {
            mp = MediaPlayer().apply {
                ctx.assets.openFd(LessonVideo.FILE).use { setDataSource(it.fileDescriptor, it.startOffset, it.length) }
                setSurface(Surface(t)); setOnPreparedListener { ready = true; length = it.duration / 1000f; seek(at); if (want) { want = false; toggle() } }
                setOnCompletionListener { this@LessonPlayer.playing = false }; setOnErrorListener { _, a, b -> error = "ما اشتغل الفيديو ($a/$b)"; true }
                prepareAsync()
            }
        }.onFailure { error = "فيديو الدرس مو موجود بهالنسخة" }
    }
    override fun onSurfaceTextureSizeChanged(t: SurfaceTexture, w: Int, h: Int) {}
    override fun onSurfaceTextureUpdated(t: SurfaceTexture) {}
    override fun onSurfaceTextureDestroyed(t: SurfaceTexture): Boolean { release(); return true }
    fun toggle() { val m = mp?.takeIf { ready } ?: run { want = true; started = true; return }; if (m.isPlaying) m.pause() else { if (pos >= length - 0.2f) seek(0f); m.start() }; playing = m.isPlaying }
    fun play() { if (!playing) toggle() }
    fun pause() { if (playing) toggle() }
    fun seek(s: Float) { pos = s.coerceIn(0f, length); mp?.takeIf { ready }?.seekTo((pos * 1000).toLong(), MediaPlayer.SEEK_CLOSEST) }
    fun sync() { mp?.takeIf { ready && it.isPlaying }?.let { pos = it.currentPosition / 1000f } }
    fun release() { sync(); playing = false; ready = false; mp?.release(); mp = null }
}

@Composable
fun LearnScreen(onTry: () -> Unit) {
    val ctx = LocalContext.current
    val chapters = remember { LessonVideo.chapters(ctx) }
    val pl = remember { LessonPlayer(ctx) }
    var full by remember { mutableStateOf(false) }
    LaunchedEffect(pl.playing) { while (pl.playing) { pl.sync(); delay(120) } }
    val owner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    DisposableEffect(owner) {
        val o = androidx.lifecycle.LifecycleEventObserver { _, e -> if (e == androidx.lifecycle.Lifecycle.Event.ON_PAUSE) pl.pause() }
        owner.lifecycle.addObserver(o); onDispose { owner.lifecycle.removeObserver(o); pl.release() }
    }
    if (full) { FullPlayer(pl) { full = false }; return }
    Column(Modifier.fillMaxSize().background(Brand.Cream).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp)) {
        Text("تعلّم ريشة", style = MaterialTheme.typography.headlineLarge, color = Brand.DeepPurple)
        Text("درس كامل: ترسم راس ثعلب، تربط عظامه، وتخليه يتحرك", color = Brand.Muted, fontSize = 14.sp)
        Spacer(Modifier.height(12.dp))
        Player(pl, Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(feather(20))) { full = true }
        Row(Modifier.padding(vertical = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.weight(1f).height(52.dp).press(onClick = { pl.pause(); onTry() }).clip(feather(18)).background(Brand.SunnyOrange), contentAlignment = Alignment.Center) { Text("جرّب بإيدك هسه", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 16.sp) }
        }
        chapters.forEachIndexed { i, c ->
            val on = pl.pos >= c.at && (i == chapters.lastIndex || pl.pos < chapters[i + 1].at)
            Row(Modifier.fillMaxWidth().padding(bottom = 8.dp).clip(feather(16)).background(if (on) Brand.SoftPeach else Brand.Surface).clickable { pl.seek(c.at); pl.play() }.padding(12.dp)) {
                Text(LessonVideo.time(c.at), style = TextStyle(fontFamily = Display, fontSize = 18.sp), color = if (on) Brand.SunnyOrange else Brand.Muted, modifier = Modifier.width(52.dp))
                Column(Modifier.weight(1f)) {
                    Text(c.title, fontWeight = FontWeight.Bold, color = Brand.Charcoal, fontSize = 15.sp)
                    if (c.text.isNotBlank()) Text(c.text, color = Brand.Muted, fontSize = 12.sp, lineHeight = 17.sp)
                }
            }
        }
    }
}

@Composable
private fun Player(pl: LessonPlayer, modifier: Modifier, onFull: () -> Unit) {
    var bars by remember { mutableStateOf(true) }
    LaunchedEffect(bars, pl.playing) { if (bars && pl.playing) { delay(2600); bars = false } }
    Box(modifier.background(Color(0xFF0E1318)).clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, null) { bars = !bars }) {
        // الفيديو ينفتح بأول تشغيل بس؛ قبله صورة، ففتح القسم سريع
        if (pl.started) AndroidView({ TextureView(it).apply { surfaceTextureListener = pl } }, Modifier.fillMaxSize())
        else { val c = LocalContext.current; val b = remember { runCatching { c.assets.open("lesson/poster.webp").use { android.graphics.BitmapFactory.decodeStream(it) }.asImageBitmap() }.getOrNull() }; if (b != null) Image(b, null, Modifier.fillMaxSize()) }
        pl.error?.let { Text(it, color = Color.White, modifier = Modifier.align(Alignment.Center)) }
        AnimatedVisibility(bars || !pl.playing, Modifier.fillMaxSize(), enter = fadeIn(), exit = fadeOut()) {
            Box(Modifier.fillMaxSize()) {
                Box(Modifier.align(Alignment.Center).size(64.dp).press { pl.toggle() }.semantics { contentDescription = "تشغيل وإيقاف" }.clip(feather(24)).background(Brand.SunnyOrange), contentAlignment = Alignment.Center) { Icon(if (pl.playing) Ic.Pause else Ic.Play, Color.White, 28.dp) }
                // الوقت يمشي من اليسار لليمين مثل كل مشغلات الفيديو
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(Color(0x99000000)).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("${LessonVideo.time(pl.pos)} / ${LessonVideo.time(pl.length)}", color = Color.White, fontSize = 11.sp)
                        Slider(pl.pos, { pl.seek(it) }, Modifier.weight(1f).padding(horizontal = 8.dp).height(36.dp), valueRange = 0f..maxOf(pl.length, 1f), colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = Brand.SunnyOrange))
                        Box(Modifier.size(40.dp).clickable(onClick = onFull).semantics { contentDescription = "ملء الشاشة" }, contentAlignment = Alignment.Center) { Icon(Ic.Panel, Color.White, 18.dp) }
                    }
                }
            }
        }
    }
}

@Composable
private fun FullPlayer(pl: LessonPlayer, onClose: () -> Unit) {
    val act = LocalContext.current as? android.app.Activity
    androidx.activity.compose.BackHandler(onBack = onClose)
    DisposableEffect(Unit) {
        val old = act?.requestedOrientation; act?.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        val c = act?.window?.let { androidx.core.view.WindowCompat.getInsetsController(it, it.decorView) }; c?.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars())
        onDispose { if (old != null) act.requestedOrientation = old; c?.show(androidx.core.view.WindowInsetsCompat.Type.systemBars()) }
    }
    Box(Modifier.fillMaxSize().background(Color.Black), contentAlignment = Alignment.Center) { Player(pl, Modifier.aspectRatio(16f / 9f), onClose) }
}
