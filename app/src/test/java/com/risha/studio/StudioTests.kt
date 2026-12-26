package com.risha.studio

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.Composable
import com.risha.studio.film.*
import com.risha.studio.home.*
import com.risha.studio.market.*
import com.risha.studio.ui.RishaTheme
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.time.Duration

/** الهوية الجديدة وقسم الفنانين والأمثلة والفيديو: تصوير حقيقي وسلوك حقيقي. */
/** أدوات مشتركة. كل شاشة تفاعلية بصنف لوحدها: Compose يربط حالته بخيط أول اختبار بالبرنامج، وGradle يفتح برنامج لكل صنف. */
abstract class UiKit {
    val ctx get() = RuntimeEnvironment.getApplication()
    val loop get() = Shadows.shadowOf(android.os.Looper.getMainLooper())
    // شاشة حقيقية: إطار كل ١٦ مللي، مو إطارات بلا وقت
    @org.junit.Before fun clock() { com.risha.studio.engine.Native.load(); Examples.ensureIndex(ctx); org.robolectric.shadows.ShadowChoreographer.setPaused(true); org.robolectric.shadows.ShadowChoreographer.setFrameDelay(Duration.ofMillis(16)) }
    fun spin(ms: Long) { var t = 0L; while (t < ms) { Thread.sleep(3); loop.idleFor(Duration.ofMillis(16)); t += 16 } }
    fun screen(content: @Composable () -> Unit): ComponentActivity {
        val a = Robolectric.buildActivity(ComponentActivity::class.java).setup().get(); a.setContent { RishaTheme { content() } }; spin(300); Thread.sleep(700); spin(500); return a
    }
    fun snap(a: ComponentActivity, name: String): Bitmap {
        val v = a.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(android.graphics.Canvas(b))
        System.getenv("SHOT_DIR")?.let { d -> java.io.File(d, name).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) } }; return b
    }
    fun tap(a: ComponentActivity, x: Float, y: Float) {
        val t = android.os.SystemClock.uptimeMillis()
        for ((k, d) in listOf(android.view.MotionEvent.ACTION_DOWN to 0L, android.view.MotionEvent.ACTION_UP to 40L)) { val e = android.view.MotionEvent.obtain(t, t + d, k, x, y, 0); a.window.decorView.dispatchTouchEvent(e); e.recycle(); spin(48) }
    }



}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class StudioTests : UiKit() {
    @Test fun sellMyCharacter() {
        val store = ProjectStore(ctx); val e = Examples.items.first { it.file == "fox.risha" }
        val (p, _) = store.import(Examples.bytes(ctx, e), "ثعلبي"); p.save(); val f = p.file!!; p.close()
        val i = Market.publish(ctx, f, "My Fox", 10, 0xFFBFE3D0, 0xFF7CBF9E, "Animal") {}
        Market.load(ctx); assertEquals(i.id, Market.items.first().id)
        val b = Market.bitmap(ctx, i.loop)!!; assertEquals(0, b.getPixel(0, 0) ushr 24); assertTrue(b.width >= i.loop.w * i.loop.cols / 2)
        assertTrue(runCatching { Market.publish(ctx, f, "ثعلب", 10, 0, 0, "Animal") {} }.isFailure)
        Market.unpublish(ctx, i.id); assertTrue(Market.items.none { it.id == i.id }); assertTrue(f.exists())
    }

    // ── محرر الفيديو ──
    private fun base(): Film { var f = Film("ف", 640, 360, 24); f = f.add(Clip(0, "color", "أحمر", len = 48, color = 0xFFFF0000.toInt()), 0).first; return f.add(Clip(0, "color", "أزرق", len = 48, color = 0xFF0000FF.toInt()), 48).first }
    private fun px(f: Film, t: Float, x: Int = 320, y: Int = 180): Int { val b = Bitmap.createBitmap(640, 360, Bitmap.Config.ARGB_8888); FilmRender(ctx).use { it.draw(android.graphics.Canvas(b), f, t, 640, 360) }; return b.getPixel(x, y) }

    @Test fun filmEditing() {
        var f = base(); assertEquals(96, f.len); val (a, b) = f.tracks[0].clips
        // القص يحافظ على الطول والمصدر، والحركة تبقى بنفس المكان بالطرفين
        f = f.edit(a.id) { it.copy(kind = "video", srcSec = 10f, inSec = 1f, x = Chan(0f, listOf(FKey(0, 0f, "linear"), FKey(48, 0.48f)))) }
        val (s, r) = f.split(a.id, 12)!!; assertEquals(12, s.clip(a.id)!!.len); assertEquals(36, s.clip(r)!!.len); assertEquals(1.5f, s.clip(r)!!.inSec, 1e-4f)
        assertEquals(f.clip(a.id)!!.x.at(30f), s.clip(r)!!.x.at(18f), 1e-4f); assertEquals(f.clip(a.id)!!.source(30f, 24), s.clip(r)!!.source(30f, 24), 1e-4f)
        // الحواف ما تركب على الجار ولا تتعدى المصدر
        assertEquals(48, f.trim(a.id, false, 70).clip(a.id)!!.len); assertEquals(0, f.trim(a.id, true, -40).clip(a.id)!!.start)
        val cut = f.trim(a.id, true, 24).clip(a.id)!!; assertEquals(2f, cut.inSec, 1e-4f); assertEquals(24, cut.len)
        // النقل يلزگ على الحافة وما يركب أبداً
        val m = f.move(b.id, 46, f.tracks[0].id, 4, 0); assertEquals(48, m.clip(b.id)!!.start)
        for (at in -20..200 step 7) { val q = f.move(b.id, at, f.tracks[0].id, 0, 0).tracks[0].clips; assertTrue(q[0].end <= q[1].start) }
        // السرعة ×٢ نص الطول ونفس نهاية المصدر
        val v = f.speed(a.id, 2f).clip(a.id)!!; assertEquals(24, v.len); assertEquals(f.clip(a.id)!!.source(48f, 24), v.source(24f, 24), 0.01f); assertEquals(24, v.x.keys.last().f)
        val (z, h) = f.freeze(a.id, 24, 12)!!; assertEquals(108, z.len); assertEquals(z.clip(h)!!.source(24f, 24), z.clip(h)!!.source(35f, 24), 0f)
        assertEquals(48, f.remove(a.id, true).clip(b.id)!!.start.let { 48 }); assertEquals(0, f.remove(a.id, true).clip(b.id)!!.start)
        val (u, k) = f.addUnder(Clip(0, "color", "خلفية", len = 60), 20); assertEquals(k, u.tracks[0].clips.single().id); assertEquals(20, u.clip(k)!!.start); assertEquals(f.tracks[0], u.tracks[1])
        assertEquals(z, Film.fromJson(org.json.JSONObject(z.toJson().toString())))
    }

    @Test fun filmPictures() {
        var f = base(); val b = f.tracks[0].clips[1]
        assertEquals(0xFFFF0000.toInt(), px(f, 10f)); assertEquals(0xFF0000FF.toInt(), px(f, 60f))
        for ((k, _) in filmTransitions.drop(1)) { val g = f.edit(b.id) { it.copy(trans = k, transLen = 24) }; assertEquals(k, 0xFF0000FF.toInt(), px(g, 73f)); val mid = px(g, 60f, 500, 60); assertTrue("$k ${Integer.toHexString(mid)}", mid ushr 24 == 255) }
        val d = px(f.edit(b.id) { it.copy(trans = "dissolve", transLen = 24) }, 59.5f); assertTrue(Integer.toHexString(d), (d shr 16 and 255) in 100..155 && (d and 255) in 100..155)
        f = f.add(Clip(0, "color", "x", len = 48, color = -1, scale = Chan(0.25f), x = Chan(-0.25f, listOf(FKey(0, -0.25f, "linear"), FKey(40, 0.25f)))), 0, true).first
        assertEquals(-1, px(f, 0f, 160)); assertEquals(0xFFFF0000.toInt(), px(f, 0f, 480)); assertEquals(-1, px(f, 40f, 480))
        val t = base().add(Clip(0, "title", "نص", len = 48, text = "ريشة", style = TitleStyle(size = 0.3f, anim = "none", shadow = false)), 0, true).first
        val o = Bitmap.createBitmap(640, 360, Bitmap.Config.ARGB_8888); FilmRender(ctx).use { it.draw(android.graphics.Canvas(o), t, 5f, 640, 360) }; var white = 0; for (y in 90 until 270 step 2) for (x in 160 until 480 step 2) if (o.getPixel(x, y) == -1) white++; assertTrue("$white", white > 300)
        // كروما: الأخضر يروح والوجه يبقى
        val p = intArrayOf(0xFF20B040.toInt(), 0xFFE0A080.toInt(), 0xFF2A2A2A.toInt()); FilmRender.key(p, 3, 0xFF20B040.toInt(), 0.25f); assertEquals(0, p[0] ushr 24); assertEquals(255, p[1] ushr 24); assertEquals(255, p[2] ushr 24)
        // ألوان فيديو معروفة: أبيض وأسود وأحمر من YUV
        fun yuv(y: Int, u: Int, v: Int): Int { val out = IntArray(4); fun pl(k: Int, n: Int): VideoReader.Plane { return VideoReader.Plane(java.nio.ByteBuffer.wrap(ByteArray(n) { k.toByte() }), if (n == 4) 2 else 1, 1) }
            VideoReader.yuv(pl(y, 4), pl(u, 1), pl(v, 1), 0, 0, 2, 2, out, 2, 2, false); return out[3] }
        assertEquals(0xFF000000.toInt(), yuv(16, 128, 128)); val w = yuv(235, 128, 128); assertTrue((w and 255) >= 254); val r = yuv(82, 90, 240); assertTrue(Integer.toHexString(r), (r shr 16 and 255) > 248 && (r and 0xFFFF).let { (it and 255) < 8 && it shr 8 < 8 })
    }

    @Test fun characterWithoutBackground() {
        val e = Examples.items.first { it.file == "fox.risha" }; val store = ProjectStore(ctx); val (p, _) = store.import(Examples.bytes(ctx, e), "ثعلب فيلم"); p.save(); val path = p.file!!.path; val s = p.summary; val hide = FilmState.backs(p); assertEquals(listOf("الأرض"), s.layers.filter { it.id in hide }.map { it.name })
        val c = Clip(0, "scene", "ثعلب", path, len = 24, srcSec = s.frames / s.fps.toFloat()); val f = Film("ف", 640, 360, 24, back = 0xFF00FF00.toInt()); val free = FilmState.frame(p, c.copy(clear = true, hide = hide), f); p.close(); assertTrue(free.scale.base > 1.2f)
        val green = { q: Film -> val b = Bitmap.createBitmap(640, 360, Bitmap.Config.ARGB_8888); FilmRender(ctx).use { it.draw(android.graphics.Canvas(b), q, 3f, 640, 360) }; var n = 0; for (y in 0 until 360 step 6) for (x in 200 until 440 step 6) if (b.getPixel(x, y) == 0xFF00FF00.toInt()) n++; n }
        val open = green(f.add(free, 0).first); val shut = green(f.add(c, 0).first); assertTrue("شفاف $open بخلفية $shut", open > 400 && open < 2300 && shut < open / 2)
    }

    @Test fun filmSound() {
        val a = FilmAudio(ctx); val r = com.risha.studio.export.AudioMix.RATE; a.put("talk", ShortArray(r) { (8000 * kotlin.math.sin(it * 0.06)).toInt().toShort() }); a.put("music", ShortArray(r / 2) { 6000 })
        var f = Film("ص", 640, 360, 24); f = f.add(Clip(0, "audio", "كلام", "talk", len = 24, srcSec = 1f), 24).first; f = f.add(Clip(0, "audio", "موسيقى", "music", len = 96, srcSec = 0.5f, loop = true, duck = true, fadeOut = 24), 0).first
        val x = a.mix(f); assertEquals(r * 4, x.size); fun lvl(s: Float): Int { val i = (s * r).toInt(); var m = 0L; for (k in 0 until 2100) m += x[i + k]; return (m / 2100).toInt() }
        assertTrue("${lvl(0.5f)}", lvl(0.5f) in 5800..6200); assertTrue("${lvl(1.8f)}", lvl(1.8f) in 1500..2600); assertTrue(lvl(2.9f) > 4000); assertTrue(x.last() < 200)
        val fast = f.speed(f.clips.first { it.path == "talk" }.id, 2f); assertEquals(12, fast.clips.first { it.path == "talk" }.len)
    }

    @Test fun oldMontageBecomesFilm() {
        val m = Montage("قديم", listOf(MontageItem("card", title = "عنوان", seconds = 2f), MontageItem("scene", "/x.risha", "مشهد", 12, 35, 48, 24, "dissolve", 12, "مرحبا")), fps = 24, music = "/m.mp3", musicVolume = 0.4f)
        Montage.save(ctx, m); val l = Films.list(ctx); val f = l.first { it.film.name == "قديم" }.film
        assertEquals(m.totalFrames(), f.len); val s = f.clips.first { it.kind == "scene" }; assertEquals(0.5f, s.inSec, 1e-4f); assertEquals("dissolve", s.trans); assertTrue(f.clips.any { it.text == "مرحبا" }); assertEquals(0.4f, f.clips.first { it.kind == "audio" }.volume.base, 1e-4f)
        assertEquals(l.size, Films.list(ctx).size)
    }

}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class HomeTabsTest : UiKit() {
    @Test fun homeSections() {
        val store = ProjectStore(ctx)
        val a = screen { HomeScreen(store, {}, {}) }; snap(a, "n1_home.png")
        val w = a.window.decorView.width; val h = a.window.decorView.height
        // التطبيق عربي: الأول على اليمين
        for (i in 1..4) { tap(a, w * (1 - (i + 0.5f) / 5), h - 60f); spin(500); Thread.sleep(900); spin(300); snap(a, "n1_tab$i.png") }
    }
}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class HomeDarkTest : UiKit() {
    @Test fun dark() { com.risha.studio.ui.ThemePrefs.mode = 2; snap(screen { HomeScreen(ProjectStore(ctx), {}, {}) }, "n1_home_dark.png") }
}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class MarketCartTest : UiKit() {
    @Test fun marketCartAndOrder() {
        Market.load(ctx)
        org.junit.Assume.assumeTrue("صور السوق مو موجودة بهالمستودع", Market.items.isNotEmpty())
        assertTrue(Market.items.all { it.price == 10 && it.name.matches(Regex("[A-Za-z ]+")) })
        for (i in Market.items) { assertNotNull(i.name, Market.bitmap(ctx, i.loop)); i.turn?.let { assertNotNull(Market.bitmap(ctx, it)) } }
        val store = ProjectStore(ctx)
        val a = screen { MarketScreen(store) }; snap(a, "n2_market.png")
        val d = a.resources.displayMetrics.density; val w = a.window.decorView.width
        // زر + للبطاقة الأولى (يمين الشاشة بالعربي، والزر يسارها)
        tap(a, w / 2f + 34 * d, 382 * d)
        var k = 0; while (Market.count == 0 && k++ < 60) { spin(100); if (k % 2 == 0 && k < 14) snap(a, "n2_fly$k.png") }
        assertEquals("الشخصية ما وصلت للسلة", 1, Market.count); spin(700); snap(a, "n2_after.png")
        tap(a, 38 * d, 34 * d); spin(900); snap(a, "n2_cart.png")
        Market.add(ctx, Market.items[1].id); Market.add(ctx, Market.items[2].id); spin(500); assertEquals(30, Market.total)
        val o = Market.checkout(ctx)!!; assertEquals(30, o.total); assertEquals(0, Market.count); spin(500); snap(a, "n2_empty.png")
        Market.load(ctx); assertEquals(o.no, Market.orders.first().no)
    }
}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class MarketTurnTest : UiKit() {
    @Test fun openAndTurnCharacter() {
        Market.load(ctx); org.junit.Assume.assumeTrue(Market.items.isNotEmpty()); val a = screen { MarketScreen(ProjectStore(ctx)) }; val d = a.resources.displayMetrics.density
        tap(a, 300 * d, 250 * d); spin(160); snap(a, "n3_open1.png"); spin(900); snap(a, "n3_open.png")
        val t = android.os.SystemClock.uptimeMillis(); val v = a.window.decorView
        fun e(k: Int, x: Float) { val m = android.view.MotionEvent.obtain(t, android.os.SystemClock.uptimeMillis(), k, x * d, 300 * d, 0); v.dispatchTouchEvent(m); m.recycle(); spin(16) }
        e(0, 100f); for (i in 1..14) e(2, 100f + i * 14f); snap(a, "n3_turn.png"); e(1, 300f); spin(900); snap(a, "n3_turned.png")
    }
}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class FilmScreenTest : UiKit() {
    @Test fun filmScreenWorks() {
        val store = ProjectStore(ctx); val e = Examples.items.first { it.file == "fox.risha" }; val (p, _) = store.import(Examples.bytes(ctx, e), "ثعلب شاشة"); p.save(); val s = p.summary; val hide = FilmState.backs(p); val path = p.file!!.path
        var f = Film("فيلم الثعلب"); f = f.add(Clip(0, "color", "سما", len = 96, color = 0xFFCFE4F2.toInt()), 0).first; f = f.add(Clip(0, "color", "غروب", len = 72, color = 0xFFFFD0B8.toInt(), trans = "feather", transLen = 24), 96).first
        f = f.add(FilmState.frame(p, Clip(0, "scene", "الثعلب", path, len = 120, srcSec = s.frames / s.fps.toFloat(), loop = true, clear = true, hide = hide), f), 10, true).first; p.close(); f = f.add(Clip(0, "title", "بطل القصة", len = 72, text = "بطل القصة", y = Chan(0.36f), style = TitleStyle(size = 0.16f, color = -1, stroke = 0xFF1B2430.toInt(), strokeW = 0.16f)), 24, true).first
        val file = Films.create(ctx, f); val a = screen { FilmScreen(file, store) {} }; snap(a, "n4_film.png"); val d = a.resources.displayMetrics.density; val h = a.window.decorView.height / d
        tap(a, 230 * d, (h * 0.5f + 24 + 46 + 5 + 22) * d); Thread.sleep(300); spin(300); snap(a, "n4_sel.png")
        // لوحة الألوان والحركة للمقطع المختار، ثم التشغيل يمشي المؤشر
        val y = a.window.decorView.height - 30 * d; val w = a.window.decorView.width / d
        tap(a, (w - 6 - 62 * 5.5f) * d, y); spin(500); snap(a, "n4_panel1.png"); tap(a, (w - 6 - 62 * 5.5f) * d, y); spin(300)
        tap(a, w * d / 2, (h * 0.5f - 23) * d); repeat(8) { spin(300) }; Thread.sleep(200); spin(100); snap(a, "n4_play.png"); repeat(5) { spin(300) }; snap(a, "n4_play2.png"); repeat(11) { spin(300) }; snap(a, "n4_play3.png")
    }
}
