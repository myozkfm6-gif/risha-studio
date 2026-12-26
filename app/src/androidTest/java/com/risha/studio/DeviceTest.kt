package com.risha.studio

import android.graphics.Bitmap
import android.graphics.Canvas
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMetadataRetriever
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.util.Log
import android.view.FrameMetrics
import androidx.activity.compose.setContent
import androidx.compose.runtime.Composable
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.risha.studio.engine.Project
import com.risha.studio.film.*
import com.risha.studio.home.*
import com.risha.studio.ui.RishaTheme
import com.risha.studio.workspace.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** على أندرويد حقيقي (محاكي): فيديو ينفك ويتصدّر فعلاً، الشاشات تنفتح، والسلاسة تنقاس من النظام نفسه. */
@RunWith(AndroidJUnit4::class)
class DeviceTest {
    private val inst = InstrumentationRegistry.getInstrumentation()
    private val ctx get() = inst.targetContext
    private fun say(s: String) { Log.i("RISHA_LAB", s) }
    private fun example(name: String): Project { Examples.ensureIndex(ctx); val f = File(ctx.cacheDir, name); ctx.assets.open("examples/$name").use { i -> f.outputStream().use { i.copyTo(it) } }; return Project.open(f).first }
    private fun shot(name: String) { val b = inst.uiAutomation.takeScreenshot() ?: return; File(ctx.getExternalFilesDir(null), "$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) } }
    private fun lesson() = File(ctx.cacheDir, "fox.mp4").also { f -> ctx.assets.open("lesson/fox.mp4").use { i -> f.outputStream().use { i.copyTo(it) } } }

    @Test fun videoIsDecodedAndExported() {
        val v = lesson(); val sec = VideoReader(ctx, v.path).use { it.seconds }; assertTrue("الطول $sec", sec > 200f)
        val p = example("fox.risha"); val s = p.summary; val path = File(ctx.cacheDir, "fox.risha").path
        var f = Film("فحص جهاز", 640, 360, 24)
        f = f.add(Clip(0, "video", "درس", v.path, len = 72, inSec = sec - 4f, srcSec = sec), 0).first
        f = f.add(FilmState.frame(p, Clip(0, "scene", "ثعلب", path, len = 72, srcSec = s.frames / s.fps.toFloat(), clear = true, hide = FilmState.backs(p)), f), 0, true).first; p.close()
        f = f.add(Clip(0, "title", "عنوان", len = 72, text = "ريشة على جهاز"), 0, true).first
        // صورة الفيديو بيها ألوانها الحقيقية: الثعلب برتقالي مو أزرق
        val only = Film("ف", 640, 360, 24).add(Clip(0, "video", "درس", v.path, len = 24, inSec = sec - 4f, srcSec = sec), 0).first
        val b = Bitmap.createBitmap(640, 360, Bitmap.Config.ARGB_8888); FilmRender(ctx).use { it.draw(Canvas(b), only, 5f, 640, 360) }
        var orange = 0; var blue = 0; for (y in 0 until 360 step 4) for (x in 0 until 640 step 4) { val c = b.getPixel(x, y); val r = c shr 16 and 255; val g = c shr 8 and 255; val bl = c and 255; if (r > 190 && g in 70..170 && bl < 90) orange++; if (bl > 190 && r < 90) blue++ }
        say("بكسلات الفيديو: برتقالي $orange أزرق $blue"); assertTrue("برتقالي $orange أزرق $blue", orange > 150 && blue < orange / 3)
        val t = System.nanoTime(); val out = FilmExport.export(ctx, f, 640, 360, {}); say("تصدير ٣ ثواني ٣٦٠p أخذ ${(System.nanoTime() - t) / 1_000_000} ملي ثانية، ${out.length() / 1024} ك.ب، ${FilmExport.note}")
        val ex = MediaExtractor().apply { setDataSource(out.path) }; val kinds = (0 until ex.trackCount).map { ex.getTrackFormat(it).getString(MediaFormat.KEY_MIME)!! }; ex.release()
        assertTrue("$kinds", kinds.any { it.startsWith("video/") } && kinds.any { it.startsWith("audio/") })
        MediaMetadataRetriever().apply { setDataSource(out.path); val ms = extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)!!.toLong(); assertTrue("المدة $ms", ms in 2800..3300)
            val fr = getFrameAtTime(1_500_000)!!; File(ctx.getExternalFilesDir(null), "film.png").outputStream().use { fr.compress(Bitmap.CompressFormat.PNG, 90, it) }; release() }
    }

    private fun show(name: String, wait: Long = 2500, content: @Composable () -> Unit) {
        ActivityScenario.launch(MainActivity::class.java).use { a -> a.onActivity { it.setContent { RishaTheme { content() } } }; Thread.sleep(wait); shot(name) }
    }
    @Test fun screensOpen() {
        val st = ProjectStore(ctx)
        show("home") { HomeScreen(st, {}, {}) }
        show("lesson", 6000) { com.risha.studio.learn.LearnScreen {} }
        show("market") { com.risha.studio.market.MarketScreen(st) }
        val film = Films.create(ctx, Film("فيلم فحص").add(Clip(0, "color", "لون", len = 72, color = 0xFF2B7FC4.toInt()), 0).first); show("film") { FilmScreen(film, st) {} }
        show("workspace") { WorkspaceScreen(example("fox.risha"), st) {} }
    }

    /** أرقام النظام (FrameMetrics) وقت تشغيل الشخصية ٦ ثواني بمساحة العمل. */
    @Test fun playbackSmoothness() {
        val args = InstrumentationRegistry.getArguments(); val tag = args.getString("tag", "")
        // بالانعكاس: نسخة «قبل» ما بيها هالمفتاح
        if (args.getString("shapes") == "off") Class.forName("com.risha.studio.engine.ShapeCache").getDeclaredField("on").apply { isAccessible = true }.setBoolean(null, false)
        for (name in listOf("fox.risha", "set_moho_mannequin.risha")) {
            val p = example(name); val th = HandlerThread("m").apply { start() }; val ui = ArrayList<Long>(); val all = ArrayList<Long>(); var on = false; lateinit var st: WorkState
            ActivityScenario.launch(MainActivity::class.java).use { a ->
                a.onActivity { act -> act.setContent { RishaTheme { WorkspaceScreen(p, ProjectStore(ctx)) {} } }
                    act.window.addOnFrameMetricsAvailableListener({ _, m, _ -> if (on) synchronized(ui) { ui += m.getMetric(FrameMetrics.INPUT_HANDLING_DURATION) + m.getMetric(FrameMetrics.ANIMATION_DURATION) + m.getMetric(FrameMetrics.LAYOUT_MEASURE_DURATION) + m.getMetric(FrameMetrics.DRAW_DURATION); all += m.getMetric(FrameMetrics.TOTAL_DURATION) } }, Handler(th.looper)) }
                Thread.sleep(3500); a.onActivity { st = PadDriver::class.java.getDeclaredField("st").apply { isAccessible = true }.get(com.risha.studio.engine.Pad.user) as WorkState; st.playing = true }
                Thread.sleep(3000); on = true; Thread.sleep(6000); on = false; shot("play_${name.substringBefore('.')}")
                a.onActivity { st.playing = false }
            }
            th.quitSafely(); fun q(l: List<Long>, k: Double) = l.sorted().let { if (it.isEmpty()) 0L else it[((it.size - 1) * k).toInt()] / 1000 }
            val late = synchronized(ui) { all.count { it > 25_000_000 } }
            say("$tag شغل الواجهة كله ${ui.sum() / 1_000_000} ملي بـ٦ ثواني، متأخرة $late، أبطأ ${all.maxOrNull()?.div(1_000_000)} ملي — $name ${p.summary.frames} إطار: صور ${ui.size} بـ٦ ثواني (المطلوب ${p.summary.fps * 6})، شغل الواجهة نص ${q(ui, .5)} و٩٠٪ ${q(ui, .9)} و٩٩٪ ${q(ui, .99)} مايكرو، الكل نص ${q(all, .5)} و٩٠٪ ${q(all, .9)}")
            assertTrue("صور ${ui.size}", ui.size > 20)
        }
    }
}
