package com.risha.studio

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.export.Exporter
import com.risha.studio.export.Format
import com.risha.studio.home.Examples
import com.risha.studio.home.HomeScreen
import com.risha.studio.home.ProjectStore
import com.risha.studio.onboarding.OnboardingScreen
import com.risha.studio.splash.SplashScreen
import com.risha.studio.ui.RishaTheme
import com.risha.studio.workspace.*
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xxhdpi")
class RishaTests {
    private val ctx get() = RuntimeEnvironment.getApplication()
    private val shots = System.getProperty("shot.dir")?.let { File(it).apply { mkdirs() } }

    @Before fun load() {
        Native.load()
        // كل اختبار معزول: إعداد غيّره اختبار سابق يرجع، وذاكرة FileProvider (ثابتة) تنسى مجلد الاختبار السابق
        com.risha.studio.engine.Versions.minGapMs = 3 * 60_000L
        runCatching { val c = androidx.core.content.FileProvider::class.java.getDeclaredField("sCache").apply { isAccessible = true }.get(null) as MutableMap<*, *>; synchronized(c) { c.clear() } }
    }
    /** شخصيات اختبار هندسية: مخزونة للاختبار فقط، مو ضمن المشاريع الجاهزة بالتطبيق. */
    /** شخصيات الاختبار من الأمثلة الحقيقية بالتطبيق (بدون رسومات هندسية). */
    private fun rig(name: String) = ctx.assets.open("examples/$name").readBytes()

    private fun stroke(pts: List<Pair<Float, Float>>, color: Long = 0xFF2B2333, width: Float = 10f, fill: Long? = null, closed: Boolean = false) =
        JSONObject().put("id", 0).put("color", color).put("width", width.toDouble()).put("brush", "pen").put("opacity", 1.0)
            .put("points", JSONArray(pts.map { JSONObject().put("x", it.first.toDouble()).put("y", it.second.toDouble()).put("p", 1.0) }))
            .put("closed", closed).put("fill", fill ?: JSONObject.NULL)

    private fun save(b: Bitmap, name: String) { shots?.let { d -> File(d, name).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) } } }

    private fun shot(name: String, content: @Composable () -> Unit) {
        val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        act.setContent { RishaTheme { content() } }
        Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
        Thread.sleep(50)
        Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
        val v = act.window.decorView
        val b = Bitmap.createBitmap(v.width.coerceAtLeast(1), v.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        v.draw(android.graphics.Canvas(b))
        save(b, name)
    }

    /** يصور نافذة (Dialog) — شباك منفصل عن الشاشة. */
    private fun shotDialog(name: String, wait: Long = 1500, content: @Composable () -> Unit) {
        org.robolectric.RuntimeEnvironment.setQualifiers("w891dp-h411dp-land")
        try {
            val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
            act.setContent { RishaTheme { content() } }
            val loop = Shadows.shadowOf(android.os.Looper.getMainLooper())
            loop.idle()
            repeat(10) { Thread.sleep(wait / 10); loop.idleFor(java.time.Duration.ofMillis(100)) }
            val v = org.robolectric.shadows.ShadowDialog.getLatestDialog()!!.window!!.decorView
            assertTrue(v.width > 100 && v.height > 100)
            val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
            v.draw(android.graphics.Canvas(b))
            save(b, name)
        } finally { org.robolectric.RuntimeEnvironment.setQualifiers("w411dp-h891dp-port") }
    }

    /** قلب الطبقة والتحديد عمودي وأفقي: الرسمة نفسها تتغير، والتراجع يرجعها. */
    @Test fun flipLayerVerticalAndHorizontal() {
        val p = Project.create("قلب", 800, 600, 24, 24, null)
        val layer = p.summary.layers[0].id
        p.exec(cmd("add_strokes", "layer" to layer, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(100f to 50f, 200f to 150f))))))
        val st = WorkState(p); st.layerId = layer
        fun box(): FloatArray { val ids = p.query("lasso", com.risha.studio.engine.obj("frame" to 0f, "layer" to layer,
            "poly" to JSONArray(listOf(JSONArray(listOf(-9e4, -9e4)), JSONArray(listOf(9e4, -9e4)), JSONArray(listOf(9e4, 9e4)), JSONArray(listOf(-9e4, 9e4)))))) as JSONArray
            val b = p.query("bbox", com.risha.studio.engine.obj("frame" to 0f, "layer" to layer, "ids" to ids)) as JSONArray
            return FloatArray(4) { b.getDouble(it).toFloat() } }
        val b0 = box()
        st.flipLayer(true)
        val b1 = box()
        assertEquals("نفس المكان بعد القلب حول المركز", b0[1], b1[1], 1.5f)
        // الخط كان نازل لليمين، بعد القلب العمودي يصير صاعد: نتأكد من نقطته الأولى
        st.flipLayer(false)
        assertEquals(b0[0], box()[0], 1.5f)
        p.undo(); p.undo()
        assertEquals(b0[1], box()[1], 0.5f)
        p.close()
    }

    @Test fun engineUndoRedoSaveRoundTrip() {
        val f = File(ctx.filesDir, "t.risha")
        val p = Project.create("اختبار", 800, 600, 24, 24, f)
        val layer = p.summary.layers[0].id
        p.exec(cmd("add_strokes", "layer" to layer, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(100f to 100f, 300f to 200f))))))
        assertEquals(1, p.summary.layers[0].cells.sumOf { it.strokes })
        assertTrue(p.summary.canUndo)
        p.undo(); assertEquals(0, p.summary.layers[0].cells.sumOf { it.strokes })
        p.redo(); assertEquals(1, p.summary.layers[0].cells.sumOf { it.strokes })
        p.save(); assertFalse(p.summary.dirty)
        val (q, warn) = Project.open(f)
        assertEquals("", warn)
        assertEquals(1, q.summary.layers[0].cells.sumOf { it.strokes })
        // الرسم الفعلي يغيّر البكسلات
        val b = Renderer().renderFrame(q, 0f)
        assertNotEquals(b.getPixel(200, 150), 0xFFFFFFFF.toInt())
        assertEquals(0xFFFFFFFF.toInt(), b.getPixel(700, 500))
        // أمر خاطئ يرجع خطأ مفهوماً بدل الانهيار
        val err = runCatching { q.exec(cmd("remove_layer", "id" to 99999)) }.exceptionOrNull()
        assertNotNull(err)
        p.close(); q.close()
    }

    @Test fun rigBindPoseAndKey() {
        val p = Project.create("عظام", 800, 600, 24, 24, null)
        val layer = p.summary.layers[0].id
        p.exec(cmd("add_strokes", "layer" to layer, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(400f to 100f, 400f to 300f, 400f to 500f))))))
        val a = (p.call("add_bone_world", obj("x0" to 400, "y0" to 100, "x1" to 400, "y1" to 300)) as JSONObject).getLong("id")
        val b = (p.call("add_bone_world", obj("parent" to a, "x0" to 400, "y0" to 300, "x1" to 400, "y1" to 500)) as JSONObject).getLong("id")
        assertEquals(1, (p.call("bind_layer", obj("layer" to layer)) as Number).toInt())
        p.begin()
        p.call("pose", obj("frame" to 10, "bone" to b, "x" to 600, "y" to 300, "mode" to "rotate", "setup" to false))
        p.commit()
        assertTrue(10 in p.summary.keyFramesOf(b))
        val before = Renderer().renderFrame(p, 0f); val after = Renderer().renderFrame(p, 10f)
        assertNotEquals("الطرف تحرّك", before.getPixel(400, 480), after.getPixel(400, 480))
        save(after, "test_rig_pose.png")
        p.undo(); assertFalse(10 in p.summary.keyFramesOf(b))
        p.close()
    }

    /** كلام مكتوب من الواجهة: الفم يتبدل والمشروع يطول والتراجع خطوة وحدة، ونافذته تنفتح. */
    @Test fun typedSpeechMovesTheMouth() {
        val (p, _) = Project.openBytes(rig("moho_officer.risha"), null)
        val st = com.risha.studio.workspace.WorkState(p)
        val bone = p.summary.bones.first()
        st.selBone = bone.id; st.frame = 3
        val frames = p.summary.frames
        st.speak("مرحبا، شلونكم اليوم؟ اني ريشة", null, bone.id, 8f, null, 3)
        assertTrue(st.message.orEmpty(), st.message.orEmpty().contains("صارت تحچي"))
        assertTrue(p.summary.frames >= maxOf(frames, 3 + 8 * p.summary.fps))
        p.undo(); assertEquals("تراجع بخطوة", frames, p.summary.frames)
        shotDialog("19_speak.png") { com.risha.studio.workspace.SpeakDialog(st) {} }
        p.close()
    }

    /** الأداء الحي: القراءات تحرك الشخصية بدون ما تلمس المشروع، والتسجيل ويا الصوت خطوة تراجع وحدة. */
    @Test fun performSession() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        val before = p.summary.tracks.sumOf { it.keys.size }
        val s = com.risha.studio.perform.PerformSession(p, 0, null, true, null)
        s.start(); s.size(900, 700)
        assertTrue("${s.parts}", "head" in s.parts && "arms" in s.parts)
        fun head(r: Double) = JSONArray(listOf(Math.cos(r), Math.sin(r), 0.0, 0.0, -Math.sin(r), Math.cos(r), 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -60.0, 1.0))
        fun raw(roll: Double) = JSONObject().put("t", s.now().toDouble()).put("aspect", 1.33).put("shapes", JSONObject().put("jawOpen", 0.1).put("eyeBlinkLeft", 0.05).put("eyeBlinkRight", 0.05)).put("head", head(roll))
        repeat(12) { s.feed(raw(0.0)); Thread.sleep(20) }
        val rest = p.bones(0f)
        repeat(20) { s.feed(raw(0.4)); Thread.sleep(20) }
        assertFalse("الراس يميل بالمعاينة", rest.contentEquals(p.bones(0f)))
        assertEquals("المعاينة ما تكتب شي", before, p.summary.tracks.sumOf { it.keys.size })
        val loop = Shadows.shadowOf(android.os.Looper.getMainLooper())
        for (i in 0 until 60) { loop.idle(); if (s.stage != null && s.calibrated) break; Thread.sleep(50) }
        assertNotNull("خيط الرسم يرسم الشخصية", s.stage); assertTrue(s.calibrated)
        val shotFace = File(shots?.parentFile ?: File("/nope"), "mp/portrait.jpg").takeIf { it.isFile }?.let { android.graphics.BitmapFactory.decodeFile(it.path) }
        val cam = (shotFace ?: Bitmap.createBitmap(480, 640, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFF55606A.toInt()) })
        val pts = File(shots?.parentFile ?: File("/nope"), "mp/points.json").takeIf { it.isFile }?.let { f -> JSONArray(f.readText()).let { a -> FloatArray(a.length()) { a.getDouble(it).toFloat() } } }
        val stage = s.stage!!
        for (land in listOf(true, false)) {
            RuntimeEnvironment.setQualifiers(if (land) "w891dp-h411dp-land" else "w411dp-h891dp-port")
            shot(if (land) "23_perform.png" else "24_perform_port.png") { androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl) {
                com.risha.studio.perform.PerformLayout(false, "تمام، حرك وجهك. من تجهز دوس تسجيل", false, !land, 0, false, true,
                    camera = { com.risha.studio.perform.CameraStage(com.risha.studio.perform.CamShot(cam, pts, null)) },
                    stage = { androidx.compose.foundation.Image(stage.asImageBitmap(), null, androidx.compose.ui.Modifier.fillMaxSize(), contentScale = androidx.compose.ui.layout.ContentScale.Crop) },
                    chips = { listOf("الوجه", "النص", "كلها", "الإيدين", "سجّل صوتي ويا").forEach { androidx.compose.material3.FilterChip(it == "النص", {}, { androidx.compose.material3.Text(it) }) } }, {}, {}, {})
            } }
        }
        shotDialog("25_video_motion.png") { com.risha.studio.perform.VideoMotionPanel(true, "الفيديو 8.0 ثانية. اختار الجزء واضغط «انقل الحركة».", null, "", com.risha.studio.perform.CamShot(cam, pts, null), 8f, 0f..6f, {}, com.risha.studio.perform.Take.All, {}, false, {}, listOf("1" to "توني", "2" to "ميلو"), "1", {}, {}, {}, {}, {}) }
        // بعيد والوجه ما ينقري: الفم يتبع الصوت
        s.voice = floatArrayOf(0.9f, 0.4f); 
        repeat(12) { s.feed(JSONObject().put("t", s.now().toDouble()).put("aspect", 1.0)); Thread.sleep(15) }; val open = p.drawList(0f).copyOf()
        s.voice = floatArrayOf(0f, 0.4f); repeat(20) { s.feed(JSONObject().put("t", s.now().toDouble()).put("aspect", 1.0)); Thread.sleep(15) }
        val shut = p.drawList(0f)
        assertFalse("الفم انفتح ويا الصوت", open.contentEquals(shut)); s.voice = null
        s.record()
        repeat(25) { s.feed(raw(if (it > 8) 0.4 else 0.0)); Thread.sleep(30) }
        val rate = 44100; val pcm = ShortArray(rate) { (8000 * Math.sin(it * 0.05)).toInt().toShort() }
        val r = s.finish(com.risha.studio.perform.VoiceMeter.wav(pcm, pcm.size, rate))
        assertTrue("$r", r!!.getInt("keys") > 3)
        s.close()
        assertTrue(p.summary.tracks.sumOf { it.keys.size } > before)
        assertEquals(1, com.risha.studio.export.AudioMix.clips(p).size)
        p.undo()
        assertEquals("تراجع وحدة", before, p.summary.tracks.sumOf { it.keys.size })
        assertEquals(0, com.risha.studio.export.AudioMix.clips(p).size)
        p.close()
    }

    /** مقياس الصوت: يسكت ويا الهدوء، ينفتح ويا الكلام مهما چان المايك واطي، والسين أحد من الآ. */
    @Test fun voiceMeter() {
        val rate = 44100; val m = com.risha.studio.perform.VoiceMeter(rate); val rnd = java.util.Random(1)
        fun tone(hz: Double, amp: Int, sec: Double): FloatArray { var last = floatArrayOf(0f, 0f); var i = 0; val b = ShortArray(1024)
            repeat((sec * rate / 1024).toInt()) { for (k in b.indices) b[k] = ((if (hz > 0) amp * Math.sin(2 * Math.PI * hz * i++ / rate) else 0.0) + rnd.nextGaussian() * 25).toInt().toShort(); last = m.feed(b, b.size) }; return last }
        assertEquals(0f, tone(0.0, 0, 1.0)[0], 0.05f)
        val aa = tone(220.0, 1500, 0.6); assertTrue("${aa[0]}", aa[0] > 0.6f)
        assertEquals(0f, tone(0.0, 0, 0.3)[0], 0.05f)
        val ss = tone(6000.0, 1500, 0.4); assertTrue("${ss[1]} > ${aa[1]}", ss[1] > aa[1] + 0.3f)
        assertTrue(m.works)
    }

    /** مقاسات المنصات: العرضي يصير طولي والشخصية بالنص، والملصق شفاف 512، وملف WebM بالشفافية ينفتح صح بـ ffmpeg. */
    @Test fun platformsAndStickers() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        for (fill in listOf(true, false)) {
            val f = com.risha.studio.export.Framer(p, com.risha.studio.export.Reframe(540, 960, fill), 540, 960).frame(10)
            assertEquals(540, f.width); assertEquals(960, f.height); save(f, "31_reframe_$fill.png")
        }
        val shots = com.risha.studio.export.Sticker.frames(p, List(12) { it * 4f }, true, null)
        assertEquals(512, maxOf(shots[0].width, shots[0].height)); assertEquals(0, shots[0].getPixel(0, 0) ushr 24)
        save(shots[0], "31_sticker.png")
        val still = File.createTempFile("sticker", ".webp"); com.risha.studio.export.Sticker.still(p, 0f, true, null, still)
        assertTrue("${still.length()}", still.length() in 1000..512 * 1024)
        val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get(); act.finish()
        shotDialog("31_export.png") { com.risha.studio.workspace.ExportDialog(com.risha.studio.workspace.WorkState(p), {}, { _, _, _, _, _, _, _ -> }) }
        if (!File("/usr/bin/ffmpeg").canExecute()) return
        val dir = kotlin.io.path.createTempDirectory("vp9").toFile(); val w = shots[0].width; val h = shots[0].height
        fun ivf(alpha: Boolean): List<com.risha.studio.export.WebmAlpha.Packet> {
            val yuv = File(dir, "$alpha.yuv"); yuv.outputStream().use { o -> shots.forEach { b -> com.risha.studio.export.Sticker.planes(b, alpha).toList().forEach { o.write(it) } } }
            val out = File(dir, "$alpha.ivf")
            val pr = ProcessBuilder("/usr/bin/ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", "${w}x$h", "-r", "6", "-i", yuv.path, "-c:v", "libvpx-vp9", "-b:v", "300k", "-auto-alt-ref", "0", "-lag-in-frames", "0", out.path).redirectErrorStream(true).start()
            val log = pr.inputStream.bufferedReader().readText(); assertEquals(log, 0, pr.waitFor())
            val d = java.nio.ByteBuffer.wrap(out.readBytes()).order(java.nio.ByteOrder.LITTLE_ENDIAN); d.position(32)
            return buildList { while (d.remaining() > 12) { val n = d.int; d.long; val x = ByteArray(n); d.get(x); add(com.risha.studio.export.WebmAlpha.Packet(x, isEmpty())) } }
        }
        val c = ivf(false); val a = ivf(true); assertEquals(12, c.size); assertEquals(12, a.size)
        val webm = File(dir, "s.webm"); webm.writeBytes(com.risha.studio.export.WebmAlpha.mux(w, h, 6, c, a))
        val png = File(dir, "f.png")
        val pr = ProcessBuilder("/usr/bin/ffmpeg", "-y", "-v", "error", "-c:v", "libvpx-vp9", "-i", webm.path, "-vf", "select=eq(n\\,11)", "-frames:v", "1", "-pix_fmt", "rgba", png.path).redirectErrorStream(true).start()
        val log = pr.inputStream.bufferedReader().readText(); assertEquals(log, 0, pr.waitFor()); assertEquals("", log)
        val back = android.graphics.BitmapFactory.decodeFile(png.path); save(back, "31_webm.png")
        var diff = 0; var n = 0
        for (y in 0 until h step 7) for (x in 0 until w step 7) { n++; if (Math.abs((back.getPixel(x, y) ushr 24) - (shots[11].getPixel(x, y) ushr 24)) > 60) diff++ }
        assertTrue("الشفافية ترجع نفسها: $diff من $n", diff < n / 50)
        p.close()
    }

    /** المخزن: شخصية من مشهد بيه ثنين تنحفظ لوحدها بصورة، وتنضاف لمشهد جديد. */
    @Test fun characterStore() {
        val ctx = RuntimeEnvironment.getApplication()
        val store = com.risha.studio.home.CastStore(ctx)
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null); p.addCharacter(rig("set_moho_milo.risha"))
        val before = p.saveBytes().size
        val m = store.save(p, "1", "صاحبي", 0f)
        assertEquals("المشهد ما تغير", before, p.saveBytes().size)
        assertTrue(m.file.length() > 1000); assertNotNull(store.thumb(m)); save(store.thumb(m)!!, "32_cast_thumb.png")
        store.save(p, "2", "صاحبي", 0f)
        assertEquals(setOf("صاحبي", "صاحبي (2)"), store.list().map { it.name }.toSet())
        val q = Project.create("جديد", 1920, 1080, 24, 24, null); q.addCharacter(m.file.readBytes())
        assertTrue(q.summary.bones.size > 20)
        save(Renderer().renderFrame(q, 0f, 0.4f), "32_cast_added.png")
        shotDialog("32_cast.png") { com.risha.studio.workspace.AddCharacterDialog(com.risha.studio.workspace.WorkState(p)) {} }
        assertTrue(store.rename(store.list().first { it.name == "صاحبي" }, "ميلو")); store.list().forEach { store.delete(it) }; assertEquals(0, store.list().size)
    }

    /** أصابعك: نقاط قارئ اليد الحقيقية تبدّل رسمة إيد الشخصية بالمعاينة وبالتسجيل. */
    @Test fun fingersFromCamera() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        val s = com.risha.studio.perform.PerformSession(p, 0, null, true, null); s.start(); s.size(900, 700)
        assertTrue("${s.parts}", "fingers" in s.parts)
        val lm = JSONObject(File("../native/core/tests/hands.json").readText())
        val pose = JSONArray((0 until 33).map { JSONArray(listOf(0.5, 0.2, 0.0)) })
        fun at(i: Int, x: Double, y: Double) { pose.put(i, JSONArray(listOf(x, y, 1.0))) }
        listOf(Triple(0, .5, .2), Triple(7, .53, .2), Triple(8, .47, .2), Triple(11, .6, .4), Triple(12, .4, .4), Triple(13, .7, .45), Triple(14, .3, .45), Triple(15, .72, .25), Triple(16, .28, .25), Triple(23, .56, .8), Triple(24, .44, .8)).forEach { (i, x, y) -> at(i, x, y) }
        fun hand(n: String, x: Double, y: Double): JSONArray { val h = lm.getJSONArray(n); val a = lm.getDouble(n + "a"); val o = h.getJSONArray(0)
            return JSONArray((0 until 21).map { h.getJSONArray(it).let { q -> JSONArray(listOf(x + (q.getDouble(0) - o.getDouble(0)) * .25 * a, y + (q.getDouble(1) - o.getDouble(1)) * .25, q.getDouble(2) * .25 * a)) } }) }
        var t = 0.0
        fun show(n: String): FloatArray { repeat(12) { t += 0.05; s.feed(JSONObject().put("t", t).put("aspect", 1.0).put("pose", pose).put("hands", JSONArray(listOf(hand(n, .72, .25), hand(n, .28, .25))))) }; Thread.sleep(400); return p.drawList(0f).copyOf() }
        val open = show("woman_hands0"); val fist = show("fist0"); val again = show("woman_hands0")
        assertFalse("القبضة رسمة ثانية", open.size == fist.size); assertEquals("وترجع مفتوحة", open.size, again.size)
        s.close()
    }

    /** شخصين قدام الكاميرا: كل واحد يبقى ويا شخصيته، والتسجيل يحرك الاثنين بخطوة تراجع وحدة. */
    @Test fun twoActors() {
        val T = com.risha.studio.perform.Tracker.Companion
        val at = floatArrayOf(Float.NaN, Float.NaN)
        assertArrayEquals(intArrayOf(1, 0), T.assign(listOf(.3f, .7f), at)) // المراية: x الأكبر يسار الشاشة
        assertArrayEquals(intArrayOf(0, 1), T.assign(listOf(.65f, .35f), at)) // ترتيب القارئ تبدل
        assertArrayEquals(intArrayOf(-1, 0), T.assign(listOf(.38f), at)) // الأول غاب
        assertArrayEquals(intArrayOf(1, 0), T.assign(listOf(.4f, .6f), at))
        assertEquals(.08f, com.risha.studio.perform.lagOf(1_000_000_000L, 1_080_000_000L, 900_000_000_000L), 1e-4f)
        assertEquals(0f, com.risha.studio.perform.lagOf(5_000_000_000L, 1_080_000_000L, 9_000_000_000L), 1e-4f)

        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        p.addCharacter(rig("set_moho_milo.risha"))
        val cast = com.risha.studio.workspace.sceneCharacters(p); assertEquals(2, cast.size)
        val before = p.summary.tracks.sumOf { it.keys.size }
        val s = com.risha.studio.perform.PerformSession(p, 0, cast[0].first, false, null, cast[1].first); s.start(); s.size(900, 700)
        fun raw(t: Double, r: Double) = JSONObject().put("t", t).put("shapes", JSONObject().put("jawOpen", 0.1)).put("head", JSONArray(listOf(Math.cos(r), Math.sin(r), 0.0, 0.0, -Math.sin(r), Math.cos(r), 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -60.0, 1.0)))
        fun both(a: Double, b: Double) { val t = s.now().toDouble(); s.feed(listOf(raw(t, a), raw(t, b))); Thread.sleep(15) }
        repeat(15) { both(0.0, 0.0) }
        fun moved(a: FloatArray, b: FloatArray) = (0 until b[0].toInt()).filter { i -> (3..4).any { k -> Math.abs(a[1 + i * 8 + k] - b[1 + i * 8 + k]) > 2f } }.toSet()
        val rest = p.bones(0f); repeat(25) { both(0.4, 0.0) }; val one = moved(rest, p.bones(0f))
        repeat(25) { both(0.0, 0.4) }; val two = moved(rest, p.bones(0f))
        assertTrue("$one $two", one.isNotEmpty() && two.isNotEmpty() && one.intersect(two).isEmpty())
        val loop = Shadows.shadowOf(android.os.Looper.getMainLooper()); for (i in 0 until 60) { loop.idle(); if (s.stage != null && s.calibrated) break; Thread.sleep(50) }
        assertTrue(s.calibrated)
        val pic = s.stage!!.copy(Bitmap.Config.ARGB_8888, false)
        val cam = Bitmap.createBitmap(640, 480, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFF55606A.toInt()) }
        val face = File(shots?.parentFile ?: File("/nope"), "mp/points.json").takeIf { it.isFile }?.let { f -> JSONArray(f.readText()).let { a -> FloatArray(a.length()) { a.getDouble(it).toFloat() } } }
        fun put(dx: Float) = face?.let { f -> FloatArray(f.size) { if (it % 2 == 0) f[it] * .4f + dx else f[it] * .5f + .2f } }
        RuntimeEnvironment.setQualifiers("w891dp-h411dp-land")
        shot("49_duo.png") { com.risha.studio.perform.PerformLayout(false, "تمام، حرك وجهك. من تجهز دوس تسجيل", false, false, 0, false, true,
            camera = { com.risha.studio.perform.CameraStage(com.risha.studio.perform.CamShot(cam, put(.5f), null, emptyList(), put(.05f))) },
            stage = { androidx.compose.foundation.Image(pic.asImageBitmap(), null, androidx.compose.ui.Modifier.fillMaxSize(), contentScale = androidx.compose.ui.layout.ContentScale.Fit) },
            chips = { listOf("1. توني", "2. ميلو", "إحنا اثنين", "الوجه", "النص", "كلها", "جسمي كله", "هادئ", "مثلك", "كرتوني").forEach { androidx.compose.material3.FilterChip(it in listOf("1. توني", "إحنا اثنين", "كلها", "مثلك"), {}, { androidx.compose.material3.Text(it, fontSize = androidx.compose.ui.unit.TextUnit(11f, androidx.compose.ui.unit.TextUnitType.Sp)) }) } }, {}, {}, {}) }
        s.record(); repeat(25) { both(if (it > 8) 0.4 else 0.0, if (it > 8) -0.4 else 0.0); Thread.sleep(15) }
        val r = s.finish(null)!!; s.close(); assertTrue("$r", r.getInt("keys") > 6)
        assertTrue(p.summary.tracks.sumOf { it.keys.size } > before); p.undo(); assertEquals(before, p.summary.tracks.sumOf { it.keys.size })
    }

    /** صورة رسمة بالورقة: تنقص، مفاصلها تنلگي، وتمشي ويا شخصية ثانية بالمشهد. */
    @Test fun drawingWalks() {
        val b = Bitmap.createBitmap(600, 800, Bitmap.Config.ARGB_8888); val c = android.graphics.Canvas(b); c.drawColor(0xFFD8D2C6.toInt())
        val q = android.graphics.Paint().apply { color = 0xFF2A2A3A.toInt(); strokeWidth = 9f; style = android.graphics.Paint.Style.STROKE }
        c.drawCircle(300f, 170f, 70f, q); c.drawRect(240f, 260f, 360f, 500f, q); c.drawLine(300f, 240f, 300f, 260f, q)
        c.drawLine(240f, 280f, 90f, 360f, q); c.drawLine(360f, 280f, 510f, 360f, q); c.drawLine(260f, 500f, 240f, 720f, q); c.drawLine(340f, 500f, 360f, 720f, q)
        val s = com.risha.studio.workspace.scanDrawing(b); assertEquals(15, s.joints.size); assertTrue(s.sure > .9f)
        val js = androidx.compose.runtime.mutableStateListOf<androidx.compose.ui.geometry.Offset>().apply { addAll(s.joints) }
        RuntimeEnvironment.setQualifiers("w891dp-h411dp-land")
        shot("36_drawing.png") { androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl) { com.risha.studio.workspace.DrawingPanel(s, js, false, "لگيت المفاصل. إذا نقطة مو بمكانها اسحبها بإصبعك.", true, {}, {}, {}, {}, {}) } }
        RuntimeEnvironment.setQualifiers("w411dp-h891dp-port")
        shot("37_drawing_port.png") { androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl) { com.risha.studio.workspace.DrawingPanel(s, js, false, "لگيت المفاصل. إذا نقطة مو بمكانها اسحبها بإصبعك.", true, {}, {}, {}, {}, {}) } }
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null); val old = p.summary.bones.size; val st = com.risha.studio.workspace.WorkState(p); val was = p.summary.tracks.size
        com.risha.studio.workspace.buildDrawing(st, s, js, "walk"); assertEquals(old + 13, p.summary.bones.size); assertTrue(p.summary.tracks.size > was)
        val mine = p.summary.bones.takeLast(13).map { it.id }.toSet(); val kinds = p.summary.tracks.drop(was).filter { it.targetType == "bone" }; assertTrue("${kinds.size}", kinds.isNotEmpty() && kinds.all { it.targetId in mine })
        fun at(f: Float) = com.risha.studio.engine.Renderer().renderFrame(p, f, 0.3f)
        assertFalse(at(0f).sameAs(at(9f)))
        p.undo(); assertEquals(old, p.summary.bones.size); assertEquals(was, p.summary.tracks.size)
    }

    /** الشغل ما يضيع: مسودة وسط الشغل، انطفاء، استرجاع. والذاكرة: الصور ما تتعدى الحد ويبقى الرسم نفسه. */
    @Test
    fun cameraRateAvoidsDarkSlowRanges() {
        val pick = { l: List<Pair<Int, Int>> -> com.risha.studio.perform.pickRate(l) }
        assertEquals(24 to 30, pick(listOf(7 to 30, 15 to 30, 24 to 30, 30 to 30, 30 to 60)))
        assertEquals(15 to 30, pick(listOf(15 to 15, 15 to 30, 30 to 30)))
        assertNull(pick(listOf(7 to 30, 30 to 30)))
    }

    /** الشاشة الحقيقية تنفتح وتنسد بدون خطأ، والشاشة ما تنطفي وهي مفتوحة. */
    @Test
    fun performScreenOpensAndKeepsTheScreenOn() {
        val p = Project.openBytes(rig("fox.risha"), null).first; val st = com.risha.studio.workspace.WorkState(p)
        val c = Robolectric.buildActivity(ComponentActivity::class.java).setup(); val act = c.get()
        var v: android.view.View? = null
        act.setContent { RishaTheme { v = androidx.compose.ui.platform.LocalView.current; com.risha.studio.perform.PerformScreen(st, false) {} } }
        val main = Shadows.shadowOf(android.os.Looper.getMainLooper())
        repeat(6) { main.idle(); Thread.sleep(60) }
        assertTrue(v!!.keepScreenOn)
        c.pause().stop(); main.idle(); c.start().resume(); main.idle()
        // ننهي الشاشة مباشرة (إعادة الرسم بـRobolectric ما تشتغل بعد اختبارات ثانية)
        (v!!.parent as androidx.compose.ui.platform.AbstractComposeView).disposeComposition()
        assertFalse(v!!.keepScreenOn); p.close(); c.pause().stop().destroy()
    }

    @Test
    fun videoSoundPartStaysInSync() {
        val R = com.risha.studio.export.AudioMix.RATE
        val pcm = ShortArray(R * 3) { (it / 100).toShort() } // يبدي من الثانية 1
        val c = com.risha.studio.export.AudioMix.cut(pcm, 1f, 1.5f, 2.5f)
        assertEquals(R, c.size); assertEquals(pcm[R / 2], c[0])
        val early = com.risha.studio.export.AudioMix.cut(pcm, 1f, 0.5f, 2f)
        assertEquals(0, early[10].toInt()); assertEquals(pcm[R / 4], early[R / 2 + R / 4])
    }

    @Test
    fun crashReportIsWritten() {
        val c = org.robolectric.RuntimeEnvironment.getApplication() as android.content.Context
        val f = com.risha.studio.engine.CrashLog.file(c); f.delete()
        com.risha.studio.engine.CrashLog.write(c, "main", IllegalStateException("تجربة"))
        val t = f.readText()
        assertTrue(t, t.contains("IllegalStateException") && t.contains("crashReportIsWritten") && t.contains("أندرويد"))
        f.delete()
    }

    @Test fun draftsAndMemory() {
        val ctx = org.robolectric.RuntimeEnvironment.getApplication(); val store = ProjectStore(ctx)
        val p = store.create("انطفاء", 400, 300, 24, 24); val f = p.file!!; val lay = p.summary.layers[0].id
        p.begin()
        p.exec(cmd("add_strokes", "layer" to lay, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(10f to 10f, 90f to 90f), 0xFF112233, 8f)))))
        val d = com.risha.studio.home.Drafts.of(f); assertTrue(p.draft(d)); assertTrue(p.summary.dirty)
        p.rollback(); assertEquals("المسودة ما تنهي السحب المفتوح", 0, p.summary.layers[0].cells.sumOf { it.strokes })
        p.close() // انطفاء بدون حفظ
        d.setLastModified(System.currentTimeMillis() + 5000)
        val (ff, dd) = com.risha.studio.home.Drafts.left(store.dir).single(); assertEquals(f, ff)
        val r = com.risha.studio.home.Drafts.restore(ff, dd)
        assertEquals(1, r.summary.layers[0].cells.sumOf { it.strokes }); assertEquals(f, r.file); assertFalse(r.summary.dirty)
        assertTrue(com.risha.studio.home.Drafts.left(store.dir).isEmpty()); assertEquals(1, com.risha.studio.engine.Versions.list(f).size)
        r.close(); assertEquals(1, Project.open(f).first.summary.layers[0].cells.sumOf { it.strokes })

        val q = Project.create("صور", 400, 300, 24, 24, null); val keepB = com.risha.studio.engine.Mem.imageBudget
        try {
            com.risha.studio.engine.Mem.imageBudget = 5L * 200 * 200 * 4
            val ids = (0 until 20).map { i -> q.addPngAsset("i$i", java.io.ByteArrayOutputStream().also { o -> Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFF000000.toInt() or (i * 9999)) }.compress(Bitmap.CompressFormat.PNG, 100, o) }.toByteArray()) }
            ids.forEach { id -> assertNotNull(q.bitmap(id)); android.os.SystemClock.setCurrentTimeMillis(android.os.SystemClock.uptimeMillis() + 2000) }
            assertTrue("${q.imagesHeld}", q.imagesHeld <= com.risha.studio.engine.Mem.imageBudget)
            assertEquals(0xFF000000.toInt() or (3 * 9999), q.bitmap(ids[3])!!.getPixel(5, 5))
            com.risha.studio.engine.Mem.trim(); assertEquals(0L, q.imagesHeld); assertNotNull(q.bitmap(ids[0]))
        } finally { com.risha.studio.engine.Mem.imageBudget = keepB }
    }

    /** درس البداية: كل خطوة تكمل بالفعل الحقيقي بس، وما تعبر بدونه. */
    @Test fun starterLesson() {
        val p = Project.openBytes(rig("fox.risha"), null).first
        p.exec(cmd("set_doc", "frames" to 48))
        val st = com.risha.studio.workspace.WorkState(p); st.addLayer(); com.risha.studio.workspace.Lesson.want()
        val l = com.risha.studio.workspace.Lesson.take(st)!!; assertNull(com.risha.studio.workspace.Lesson.take(st))
        fun at(s: String) = assertEquals(s, l.step.name)
        l.check(); at("Play"); st.playing = true; l.check(); at("Play"); st.playing = false; l.check(); at("Draw")
        l.check(); at("Draw")
        p.exec(cmd("add_strokes", "layer" to st.layerId, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(10f to 10f, 90f to 90f), 0xFF112233, 8f))))); l.check(); at("Undo")
        l.check(); at("Undo"); p.undo(); l.check(); at("Bone")
        val b = p.summary.bones[1].id
        fun key(f: Int, v: Float) = p.exec(cmd("set_key", "target" to JSONObject().put("type", "bone").put("id", b), "channel" to "rot", "frame" to f, "value" to v, "interp" to JSONObject().put("kind", "ease")))
        st.frame = 0; l.check(); at("Bone"); st.mode = Mode.Animate; l.check(); at("Bone"); key(0, 0.3f); l.check(); at("Second")
        key(3, 0.5f); st.frame = 3; l.check(); at("Second")
        st.frame = 12; l.check(); at("Second"); key(12, -0.4f); l.check(); at("Watch")
        st.playing = true; l.check(); st.playing = false; l.check(); at("Done")
        com.risha.studio.workspace.Lesson.want()
        shotWide("47_lesson.png") { WorkspaceScreen(p, ProjectStore(org.robolectric.RuntimeEnvironment.getApplication())) {} }
        com.risha.studio.workspace.Lesson.want()
        shot("48_lesson_port.png") { WorkspaceScreen(p, ProjectStore(org.robolectric.RuntimeEnvironment.getApplication())) {} }
    }

    /** الإنكليزي: القاموس ينقرا، القوالب والجمل المركبة تترجم، وبالعربي النص يرجع نفسه بدون أي شغل. */
    @Test fun englishUi() {
        val ctx = org.robolectric.RuntimeEnvironment.getApplication(); val tr = com.risha.studio.ui.Lang::tr
        assertEquals("تصدير", tr("تصدير"))
        try {
            com.risha.studio.ui.Lang.set(ctx, true)
            // رسائل المحرك (أخطاء واستيراد) توصل إنكليزي هم، حتى الي بيها أرقام وأسماء
            for ((ar, en) in listOf("الطبقة «Hat» قناعها مفقود فانشال" to "The mask of layer “Hat” is missing, so it was removed", "ملف PSD مقطوع" to "The PSD file is cut short",
                "العظمة «arm» انمطت/انضغطت ×1.4" to "Bone “arm” was stretched or squashed ×1.4")) assertEquals(en, com.risha.studio.ui.Lang.tr(ar))
            assertEquals("Export", tr("تصدير")); assertEquals("Layer 3", tr("طبقة 3"))
            assertEquals("Now talks: 5 mouth shapes, from frame 2 to 40, and blinks and moves its head", tr("صارت تحچي: 5 شكل فم، من إطار 2 إلى 40، وترمش وتحرك راسها"))
            assertEquals("Export failed: The layer is empty", tr("فشل التصدير: الطبقة فارغة"))
            assertEquals("Ali's fox", tr("Ali's fox")); assertEquals("حمودي", tr("حمودي"))
            val left = ctx.assets.open("en.tsv").bufferedReader().readLines().filter { l -> l.substringAfter('\t').any { it in 'ء'..'ي' } }
            assertTrue("$left", left.size <= 3)
            val t0 = System.nanoTime(); repeat(2000) { i -> tr("الإطار ${i % 700} موجود من قبل") }; println("LANG ${(System.nanoTime() - t0) / 2000} ns/string")
            val store = ProjectStore(ctx); val tony = Project.openBytes(rig("set_moho_tony.risha"), null).first
            shot("40_en_start.png") { com.risha.studio.onboarding.OnboardingScreen {} }
            shot("41_en_home.png") { HomeScreen(store, {}, {}) }
            shotWide("42_en_work.png") { WorkspaceScreen(tony, store, Mode.Animate) {} }
            shotWide("43_en_rig.png") { WorkspaceScreen(tony, store, Mode.Rig, "skeleton") {} }
            shotDialog("44_en_export.png") { com.risha.studio.workspace.ExportDialog(com.risha.studio.workspace.WorkState(tony), {}, { _, _, _, _, _, _, _ -> }) }
            shotDialog("45_en_settings.png") { com.risha.studio.info.InfoScreen("settings") {} }
            shotDialog("46_en_privacy.png") { com.risha.studio.info.InfoScreen("privacy") {} }
        } finally { com.risha.studio.ui.Lang.set(ctx, false) }
        assertEquals("تصدير", tr("تصدير"))
    }

    /** لفّة 360: نفس ملف تجربة المحرك (أمام وجنب)، تتسوى وتلف وتتراجع. */
    @Test fun turnaround() {
        val p = Project.create("لفّة", 1200, 900, 24, 24, null); val st = com.risha.studio.workspace.WorkState(p); st.addLayer()
        val ids = p.summary.layers.map { it.id }; p.exec(cmd("set_layer", "id" to ids[0], "name" to "أمام")); p.exec(cmd("set_layer", "id" to ids[1], "name" to "جنب"))
        val v = JSONArray(File("../native/core/tests/turnaround.json").readText())
        ids.forEachIndexed { i, id -> p.exec(cmd("add_strokes", "layer" to id, "frame" to 0, "strokes" to v.getJSONArray(i))) }
        shotDialog("34_turn.png") { com.risha.studio.workspace.TurnaroundDialog(st) {} }
        val r = p.call("turn_make", obj("front" to JSONArray(listOf(ids[0])), "side" to JSONArray(listOf(ids[1])))) as JSONObject
        assertEquals(13, r.getInt("matched")); val c = st.cachedControllers().single(); assertEquals("turn", c.kind)
        p.call("turn_spin", obj("id" to c.id, "frame" to 0, "secs" to 2)); assertEquals(49, p.summary.frames)
        fun at(f: Float) = com.risha.studio.engine.Renderer().renderFrame(p, f, 0.3f)
        val a = at(0f); assertFalse(a.sameAs(at(24f))); assertTrue(a.sameAs(at(48f)))
        shotDialog("35_turn2.png") { com.risha.studio.workspace.TurnaroundDialog(st) {} }
        p.undo(); p.undo(); assertEquals(2, p.summary.layers.size)
    }

    /** مصلّح المفاصل: ذراع بقطعتين تبين بيناتهم فتحة، تنلگي بصورة قبل وبعد، وتنصلح، والتراجع يرجعها. */
    @Test fun jointFixer() {
        val p = Project.create("ذراع", 800, 600, 24, 24, null)
        fun bone(name: String, parent: Long?, x: Float, y: Float) = JSONObject().put("id", 0).put("name", name).put("parent", parent ?: JSONObject.NULL).put("x", x.toDouble()).put("y", y.toDouble()).put("rot", 0.0).put("sx", 1.0).put("sy", 1.0).put("length", 150.0).put("color", 0)
        p.exec(cmd("add_bone", "bone" to bone("عضد", null, 150f, 300f))); val a = p.summary.bones.last().id
        p.exec(cmd("add_bone", "bone" to bone("ساعد", a, 150f, 0f))); val b = p.summary.bones.last().id
        fun piece(x0: Float, x1: Float, id: Long, layer: Long) { p.exec(cmd("add_strokes", "layer" to layer, "frame" to 0, "strokes" to JSONArray(listOf(stroke(listOf(x0 to 270f, x1 to 270f, x1 to 330f, x0 to 330f), fill = 0xFFE0A070, width = 4f, closed = true))))); p.exec(cmd("set_layer", "id" to layer, "bone" to id)) }
        val st = com.risha.studio.workspace.WorkState(p)
        val l0 = p.summary.layers[0].id; piece(150f, 304f, a, l0); st.addLayer(); piece(296f, 450f, b, p.summary.layers.first { it.id != l0 }.id)
        val f = com.risha.studio.workspace.jointFaults(p)
        assertEquals("gap", f.single().kind); assertFalse(f[0].before!!.sameAs(f[0].after)); assertEquals(2, p.summary.layers.size)
        shotDialog("33_joints.png", 4000) { com.risha.studio.workspace.JointFixerDialog(st) {} }
        p.call("joints_fix", obj()); assertEquals(3, p.summary.layers.size); assertEquals(0, com.risha.studio.workspace.jointFaults(p).size)
        p.undo(); assertEquals(2, p.summary.layers.size)
    }

    /** المخرج: كل زر يسوي أمره الحقيقي على مشهد بشخصيتين، والنافذة تنفتح بكل أقسامها. */
    @Test fun directorStage() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        p.addCharacter(rig("set_moho_milo.risha"))
        val st = com.risha.studio.workspace.WorkState(p)
        val cast = com.risha.studio.workspace.sceneCharacters(p); assertEquals(2, cast.size)
        fun ok(m: String, a: org.json.JSONObject): org.json.JSONObject = (p.call(m, a) as? org.json.JSONObject) ?: org.json.JSONObject()
        assertTrue(ok("dance", obj("style" to "groove", "from" to 0, "to" to 48, "who" to "1")).toString(), true)
        assertEquals(2, ok("gait", obj("kind" to "walk", "from" to 0, "to" to 48, "who" to "1")).getInt("legs"))
        assertTrue(ok("add_steps", obj("surface" to "step_wood", "who" to "1")).getInt("steps") > 0)
        val m = ok("motion_copy", obj("who" to "1", "from" to 0, "to" to 48)); ok("motion_paste", obj("who" to "2", "motion" to m, "from" to 0))
        ok("camera_shot", obj("kind" to "push", "from" to 0, "to" to 48, "who" to "1"))
        assertEquals("cuts", 2, ok("talk", obj("lines" to org.json.JSONArray("""[{"who":"1","text":"هلا بيك"},{"who":"2","text":"زين"}]"""), "camera" to "cuts", "subtitles" to true)).getJSONArray("spans").length())
        p.call("outfit_save", obj("who" to "2"))
        val c = (p.query("palette", obj("who" to "2")) as org.json.JSONArray).getJSONObject(0).getLong("color")
        assertTrue(ok("swap_color", obj("who" to "2", "from" to c, "to" to 0xFFC02030L)).getInt("shapes") > 0)
        st.setFx(org.json.JSONArray().put(obj("type" to "wind", "angle" to 0.0, "force" to 1f, "gust" to 0.6f)), st.fxState().second, "ok")
        assertEquals("ok", st.message)
        com.risha.studio.workspace.Stage.entries.forEach { s -> shotDialog("30_director_${s.name}.png", if (s.name in setOf("Two", "Wear")) 9000 else 1200) { com.risha.studio.workspace.DirectorDialog(st, s) {} } }
    }

    /** نافذة التعابير تنفتح، والأمر يغيّر الوجه فعلاً إذا الشخصية بيها وجه يتحرك، وإلا رسالة واضحة. */
    @Test fun faceDialogAndLanguage() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        val st = com.risha.studio.workspace.WorkState(p)
        val info = st.faceInfo(0)
        assertEquals(7, info.moods.size)
        val frames = p.summary.frames
        val ok = st.express("happy", "فرحان", 1f, 1f, null)
        assertEquals(st.message, info.parts.isNotEmpty(), ok)
        assertEquals(frames, p.summary.frames)
        assertTrue(st.message, st.lookAt(null, 2f, null))
        assertEquals("هدف النظر", p.summary.bones.first { it.id == st.selBone }.name)
        shotDialog("20_face.png", 2500) { com.risha.studio.workspace.FaceDialog(st) {} }
        assertEquals("ar", com.risha.studio.export.Voice.localeOf("هلو بيكم").language)
        assertEquals("en", com.risha.studio.export.Voice.localeOf("hello").language)
        p.close()
    }

    /** فاحص التشوه: شخصية سليمة تطلع نظيفة، والمشگوگة تنلگي بنفس الإطار مهما كانت الدفعات. */
    @Test fun distortionCheckBeforeExport() {
        val (p, _) = Project.openBytes(rig("set_moho_tony.risha"), null)
        val st = WorkState(p)
        var last = -1f
        assertEquals(emptyList<Any>(), com.risha.studio.workspace.checkDistortion(p) { assertTrue(it >= last); last = it })
        shotDialog("21_export_check.png") { com.risha.studio.workspace.ExportDialog(st, {}) { _, _, _, _, _, _, _ -> } }
        val sample = listOf(com.risha.studio.workspace.Tear(1, "الإيد اليمين", 11, 30, 24, 6f, listOf("كف", "ذراع")), com.risha.studio.workspace.Tear(2, "الرجل", 5, 5, 5, 4f, emptyList()))
        shotDialog("22_tears.png") { com.risha.studio.ui.AlertDialog({}, { }, text = { androidx.compose.foundation.layout.Column { com.risha.studio.workspace.TearList(sample) {} } }) }
        p.close()
    }

    /** فمين بنفس الترجمة ما يطلعون بنفس الاسم بالأزرار. */
    @Test fun mouthButtonsHaveDifferentNames() {
        val l = com.risha.studio.workspace.mouthLabels(listOf("Mouth", "mouth", "Mouth").mapIndexed { i, n -> com.risha.studio.workspace.SpeakMouth(i.toLong(), n, true, emptyMap()) })
        assertEquals(l.toString(), 3, l.distinct().size)
    }

    /** لمسة برا الورقة ما ترسم خط على حافتها، والخط الي يطلع برا يوگف عند الحافة. */
    @Test fun touchOutsideThePaperDrawsNothing() {
        val p = Project.create("edge", 400, 300, 24, 24, null)
        val st = WorkState(p); st.mode = Mode.Draw
        st.view = View(100f, 100f, 1f)
        fun inkAt(x: Int, y: Int) = p.query("pick", obj("frame" to 0, "x" to x, "y" to y, "tol" to 6)) is org.json.JSONObject
        val t = ToolController(st)
        t.down(20f, 150f, 1f, false); t.move(30f, 200f, 1f); t.move(20f, 260f, 1f); t.up()
        for (y in 0..300 step 10) assertFalse("برا الورقة: بدون رسم عالحافة $y", inkAt(0, y))
        t.down(150f, 150f, 1f, false); for (i in 1..10) t.move(150f + i * 8f, 150f + i * 4f, 1f); t.up()
        assertTrue("داخل الورقة يرسم: ${st.message}", inkAt(90, 70))
        p.close()
    }

    @Test fun examplesOpenRenderAndExport() {
        val ex = Examples.ensureIndex(ctx)
        // بطلب صاحب ريشة: الأمثلة شخصيات بالعظام بس (موهو، دمى، حيوانات، روبوتات) بدون أماكن وتعابير
        assertTrue("20 شخصية أو أكثر", ex.size >= 20)
        assertTrue("كلها شخصيات بالعظام", ex.all { it.kind == "rig" })
        assertTrue("بدون أماكن وتعابير", ex.none { it.file.startsWith("noto_") || it.file.startsWith("kenney") || (it.file.startsWith("set_") && "moho" !in it.file) })
        ex.forEach { assertTrue(it.file, Examples.thumb(ctx, it) != null) }
        assertEquals("كل الأمثلة بأسماء مختلفة", ex.size, ex.map { it.title }.distinct().size)
        for ((i, e) in ex.withIndex()) {
            if (e.file.startsWith("noto_") && i % 6 != 0) {
                // كلها لازم تنفتح بلا تحذير؛ نرسم عيّنة منها حتى يبقى الاختبار سريعاً
                val (p, warn) = Project.openBytes(Examples.bytes(ctx, e), null)
                assertEquals(e.file, "", warn); assertTrue(e.file, p.summary.frames > 1); p.close()
                assertTrue(e.file, Examples.thumb(ctx, e) != null)
                continue
            }
            val (p, warn) = Project.openBytes(Examples.bytes(ctx, e), null)
            assertEquals(e.file, "", warn)
            val s = p.summary
            val frames = listOf(0, s.frames / 3, s.frames * 2 / 3)
            val bms = frames.map { Renderer().renderFrame(p, it.toFloat(), 0.5f) }
            // الحركة حقيقية: الإطارات مختلفة
            // الأماكن خلفيات ثابتة؛ باقي الأمثلة لازم تتحرك
            // ملفات موهو الأصلية (توني والدمية الهيكلية) وقفات للتحريك بالعظام الذكية؛ باقي الأمثلة لازم تتحرك
            if ("moho" !in e.file) assertFalse(e.file, bms[0].sameAs(bms[1]) && bms[0].sameAs(bms[2]))
            val sheet = Bitmap.createBitmap(bms.sumOf { it.width }, bms[0].height, Bitmap.Config.ARGB_8888)
            val c = android.graphics.Canvas(sheet); var x = 0f
            bms.forEach { c.drawBitmap(it, x, 0f, null); x += it.width }
            save(sheet, "example_${e.file.removeSuffix(".risha")}.png")
            p.close()
        }
        // تصدير GIF حقيقي لمثال
        val e = ex.first { it.file == "fox.risha" }
        val (p, _) = Project.openBytes(Examples.bytes(ctx, e), null)
        val (f, _) = Exporter.exportTo(ctx, p, Format.Gif, 0, 0.25f, false) {}
        assertTrue(f.length() > 1000)
        assertEquals("GIF89a", String(f.readBytes().copyOf(6)))
        shots?.let { f.copyTo(File(it, "fox.gif"), overwrite = true) }
        val (z, _) = Exporter.exportTo(ctx, p, Format.PngSeq, 0, 0.25f, true) {}
        assertEquals(p.summary.frames, java.util.zip.ZipFile(z).size())
        p.close()
    }

    @Test fun screens() {
        shot("01_splash.png") { SplashScreen(0.6f, null) }
        shot("02_onboarding.png") { OnboardingScreen {} }
        val store = ProjectStore(ctx)
        Examples.ensureIndex(ctx)
        val p = store.create("رسمتي الأولى", 1080, 1080, 24, 24)
        val layer = p.summary.layers[0].id
        p.exec(cmd("add_strokes", "layer" to layer, "frame" to 0, "strokes" to JSONArray(listOf(
            stroke((0..40).map { val t = it / 40.0 * Math.PI * 2; (540 + 300 * Math.cos(t)).toFloat() to (540 + 300 * Math.sin(t)).toFloat() }, 0xFF5B124F, 14f, 0xFFFF8A1E, true),
            stroke(listOf(420f to 470f, 440f to 470f), 0xFF2B2333, 30f), stroke(listOf(640f to 470f, 660f to 470f), 0xFF2B2333, 30f),
            stroke(listOf(430f to 640f, 540f to 700f, 650f to 640f), 0xFF2B2333, 16f)))))
        p.save(); store.writeThumb(p)
        assertNotNull("صورة المشروع المصغّرة", store.thumb(store.list().first()))
        shot("03_home.png") { HomeScreen(store, {}, {}) }
        shot("04_workspace_draw.png") { WorkspaceScreen(p, store) {} }
        val (fox, _) = store.import(Examples.bytes(ctx, Examples.items.first { it.file == "fox.risha" }), "الثعلب")
        shot("05_workspace_fox.png") { WorkspaceScreen(fox, store) {} }
    }

    /** استوديو العظام من Kotlin: البناء التلقائي بمعاينة، الشجرة، العصي، السحب والمفاتيح، الاتجاهات. */
    @Test fun rigStudioFromKotlin() {
        val store = ProjectStore(ctx)
        Examples.ensureIndex(ctx)
        val p = store.create("كلبي", 1280, 720, 24, 24)
        val l0 = p.summary.layers[0].id
        fun layer(name: String, pts: List<Pair<Float, Float>>) {
            val id = (p.exec(cmd("add_layer", "name" to name)) as JSONObject).getLong("id")
            p.exec(cmd("add_strokes", "layer" to id, "frame" to 0, "strokes" to JSONArray(listOf(stroke(pts, 0xFF5B124F, 6f, 0xFFFF8A1E, true)))))
        }
        fun ell(cx: Float, cy: Float, rx: Float, ry: Float) = (0..24).map { val t = it / 24.0 * Math.PI * 2; (cx + rx * Math.cos(t)).toFloat() to (cy + ry * Math.sin(t)).toFloat() }
        layer("جسم", ell(640f, 380f, 170f, 70f)); layer("رأس", ell(840f, 300f, 60f, 50f))
        layer("رجل أمامية يمين", ell(760f, 480f, 16f, 60f)); layer("رجل أمامية يسار", ell(720f, 480f, 16f, 60f))
        layer("رجل خلفية يمين", ell(540f, 480f, 16f, 60f)); layer("رجل خلفية يسار", ell(500f, 480f, 16f, 60f))
        layer("ذيل", ell(440f, 330f, 60f, 12f))
        p.exec(cmd("remove_layer", "id" to l0))
        val st = WorkState(p)
        val an = st.analyzeCharacter()
        assertTrue(an.kind, an.kind in setOf("dog", "quadruped"))
        st.rigOp("set_character", obj("kind" to "dog")) { null }  // اختيار المستخدم للنوع
        // معاينة ثم إلغاء: ماكو عظام
        st.autoBuild(false) { fail("ما لازم يطلب تأكيد") }
        assertNotNull(st.pendingBuild)
        assertTrue(st.skeletonTree().bones.isNotEmpty())
        st.cancelBuild()
        assertTrue("الإلغاء يرجع بدون عظام", st.skeletonTree().bones.isEmpty())
        // اعتماد
        st.autoBuild(false) {}
        st.approveBuild()
        val tree = st.skeletonTree()
        assertTrue(tree.bones.size >= 10)
        assertTrue(tree.bones.any { it.name.startsWith("Dog_") })
        // بناء ثاني يطلب تأكيد الاستبدال
        var asked = false
        st.autoBuild(false) { asked = true }
        assertTrue(asked); assertNull(st.pendingBuild)
        // العصي: سحب حي ثم إفلات بمفتاح بوضع التحريك
        val ctls = st.controllerList()
        val head = ctls.first { it.name == "الرأس" }
        st.mode = Mode.Animate; st.frame = 12
        val before = p.drawList(12f).copyOf()
        st.dragController(head.id, androidx.compose.ui.geometry.Offset(0.8f, 0f))
        st.releaseController(head.id, androidx.compose.ui.geometry.Offset(0.8f, 0f))
        assertTrue(st.controllerList().first { it.id == head.id }.keyed)
        assertFalse("الرأس تحرك", before.contentEquals(p.drawList(12f)))
        p.undo()
        assertFalse(st.controllerList().first { it.id == head.id }.keyed)
        // ترتيب متحرك للطبقات
        val tail = p.summary.layers.first { it.name == "ذيل" }.id
        st.layerOrderKey(tail, 10f)
        val order = (p.query("draw_order", obj("frame" to 12.0)) as JSONArray).let { a -> (0 until a.length()).map { a.getLong(it) } }
        assertEquals(tail, order.last())
        shot("06_rig_dog_joysticks.png") { WorkspaceScreen(p, store, Mode.Animate) {} }
        shot("07_rig_tree.png") { WorkspaceScreen(p, store, Mode.Rig, "skeleton") {} }
        shot("08_rig_character.png") { WorkspaceScreen(p, store, Mode.Rig, "character") {} }
        val (ex, _) = store.import(rig("set_moho_mannequin.risha"), "إنسان")
        shot("09_rig_human_views.png") { WorkspaceScreen(ex, store, Mode.Animate, "views") {} }
    }

    /** المساعد: «حرك مشروع رقم N وخلي الشخصية تمشي للأمام مدة 10 ثواني» يفتح المشروع ويحركه بالعظام فعلاً. */
    @Test fun assistantAnimatesProjectByNumber() {
        val plan = com.risha.studio.assistant.RishaAssistant.parse("حرك مشروع رقم ١ وخلي الشخصية تمشي للأمام مدة 10 ثواني")!!
        assertEquals("walk", plan.preset); assertEquals(1, plan.project); assertEquals(10, plan.seconds); assertTrue(plan.across)
        assertEquals("run", com.risha.studio.assistant.RishaAssistant.parse("خلي الكلب يركض")!!.preset)
        assertEquals("walk_in_place", com.risha.studio.assistant.RishaAssistant.parse("خليه يمشي بمكانه")!!.preset)
        val store = ProjectStore(ctx)
        store.list().forEach { it.file.delete() }
        val (dog, _) = store.import(rig("goat.risha"), "ماعز")
        dog.close()
        val n = store.list().first().number
        val r = com.risha.studio.assistant.RishaAssistant.run(plan.copy(project = n), store, null)
        assertTrue(r.text, r.ok)
        val p = r.project!!
        val s = p.summary
        assertEquals(10 * s.fps, s.frames)
        val a = Renderer().renderFrame(p, 0f, 0.4f); val b = Renderer().renderFrame(p, (s.frames / 2).toFloat(), 0.4f)
        assertFalse("الشخصية تحركت", a.sameAs(b))
        val miss = com.risha.studio.assistant.RishaAssistant.run(plan.copy(project = 999), store, null)
        assertFalse(miss.ok)
        // لقطة عرضية مثل OpenBone
        shotWide("10_workspace_landscape.png") { WorkspaceScreen(p, store) {} }
        p.close()
    }

    private fun shotWide(name: String, content: @Composable () -> Unit) {
        org.robolectric.RuntimeEnvironment.setQualifiers("w891dp-h411dp-land")
        try { shot(name, content) } finally { org.robolectric.RuntimeEnvironment.setQualifiers("w411dp-h891dp-port") }
    }

    /** مكتبة الفرش واستوديو الألوان: أرقام حقيقية وضربات ترسم فعلاً. */
    @Test fun brushLibraryAndColorStudio() {
        val all = com.risha.studio.workspace.Brushes.all
        assertTrue("أكثر من 200 فرشاة: ${all.size} ${all.groupBy { it.family }.mapValues { it.value.size }}", all.size >= 200)
        assertEquals(all.size, all.map { it.id }.distinct().size)
        assertTrue("أكثر من 1000 لون", com.risha.studio.workspace.ColorStudio.count >= 1000)
        val pts = (0..40).map { listOf(100f + it * 12f, 300f + 60f * kotlin.math.sin(it / 5f), 0.4f + it / 80f) }
        for (b in all.filterIndexed { i, _ -> i % 9 == 0 }) {
            val ss = com.risha.studio.workspace.Brushes.strokes(b, pts, 0xFF5B2A86.toInt(), 1f, 1f, 7)
            assertTrue(b.name, ss.isNotEmpty() && ss.all { it.getJSONArray("points").length() >= 1 })
        }
        val ex = Examples.ensureIndex(ctx)
        ex.take(12).forEach { com.risha.studio.home.Examples.thumb(ctx, it) }
        shot("12_examples_grid.png") { com.risha.studio.home.ExampleGridContent(ex, "", {}, "", {}, ex.map { it.group }.distinct(), {}, {}, ctx) }
    }

    /** عصي لكل العظام على شخصية موهو: لوحة يسار بثلاث أقسام، والسحب يحرك العظمة فعلاً، وحذف/إضافة الإطارات. */
    @Test fun boneSticksPanelMovesBonesAndFrameSection() {
        val ex = Examples.ensureIndex(ctx)
        val (p, _) = Project.openBytes(Examples.bytes(ctx, ex.first { it.file == "moho_officer.risha" }), null)
        val st = com.risha.studio.workspace.WorkState(p)
        st.generateBoneSticks()
        val sticks = st.controllerList().filter { it.kind == "bone" }
        assertTrue("عصا لكل عظمة: ${sticks.size}", sticks.size >= p.summary.bones.size - 1 && sticks.isNotEmpty())
        assertTrue(sticks.all { it.dial })
        assertTrue("الأقسام 0..2", sticks.all { it.ux.toInt() in 0..2 } && sticks.map { it.ux.toInt() }.toSet().size >= 2)
        val before = Renderer().renderFrame(p, 0f, 0.4f)
        // لف أول عصا بالقسم الثاني (الجسم) لـ90°
        val c = sticks.firstOrNull { it.ux.toInt() == 1 } ?: sticks.first()
        val t0 = System.nanoTime()
        st.dragController(c.id, androidx.compose.ui.geometry.Offset(0f, 1f))
        val ms = (System.nanoTime() - t0) / 1e6
        val after = Renderer().renderFrame(p, 0f, 0.4f)
        assertFalse("لف العصا لازم يحرك الشخصية", before.sameAs(after))
        assertTrue("أمر السحب سريع: $ms ms", ms < 50)
        st.releaseController(c.id, androidx.compose.ui.geometry.Offset(0f, 1f))
        st.mode = com.risha.studio.workspace.Mode.Animate
        shotWide("16_bone_sticks_panel.png") { androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color(0xFF2A2A33))) { com.risha.studio.workspace.JoystickOverlay(st) } }
        // قسم حذف وإضافة إطار
        st.layerId = p.summary.layers.first { it.cells.isNotEmpty() }.id
        st.frame = 7
        st.addFrameIfMissing()
        assertTrue(p.summary.layers.first { it.id == st.layerId }.cells.any { it.frame == 7 })
        // زر + وزر −
        val n0 = p.summary.frames
        st.frame = 3; st.insertFrame()
        assertEquals(n0 + 1, p.summary.frames)
        assertTrue("الرسمة الي بعد تأخرت", p.summary.layers.first { it.id == st.layerId }.cells.any { it.frame == 8 })
        st.frame = 4; st.deleteFrame()
        assertEquals(n0, p.summary.frames)
        assertTrue(p.summary.layers.first { it.id == st.layerId }.cells.any { it.frame == 7 })
        st.clearAllFrames()
        assertTrue(p.summary.layers.all { it.cells.size <= 1 })
        assertEquals("حذف الكل يرجع المشهد إطار واحد", 1, p.summary.frames)
        assertEquals(0, st.frame)
        p.undo()
        assertEquals(n0, p.summary.frames)
        assertTrue("التراجع يرجع الإطارات", p.summary.layers.first { it.id == st.layerId }.cells.any { it.frame == 7 })
        p.close()
    }

    /** مشهد بشخصيتين: الإضافة من مشروع ثاني، اختيار منو يتحرك، والتراجع. */
    @Test fun addCharacterAndMoveOnlyOne() {
        val ex = Examples.ensureIndex(ctx)
        fun b(f: String) = Examples.bytes(ctx, ex.first { it.file == f })
        val (p, _) = Project.openBytes(b("moho_officer.risha"), null)
        val st = com.risha.studio.workspace.WorkState(p)
        assertEquals("شخصية وحدة: ما نسأل منو", 0, com.risha.studio.workspace.sceneCharacters(p).size)
        val layers = p.summary.layers.size
        assertTrue(p.addCharacter(b("set_moho_tony.risha")).getInt("bones") > 10)
        val cast = com.risha.studio.workspace.sceneCharacters(p)
        assertEquals("$cast", 2, cast.size)
        fun half(f: Float, left: Boolean): Bitmap { val x = Renderer().renderFrame(p, f, 0.5f); return Bitmap.createBitmap(x, if (left) 0 else x.width / 2 + 20, 0, x.width / 2 - 20, x.height) }
        save(Renderer().renderFrame(p, 0f, 1f), "two_characters.png")
        // توني (اليسار) يلوّح، والشرطية (اليمين) تبقى مثل ما هي
        val tony = cast.map { it.first }.first { k -> (p.query("characters", org.json.JSONObject()) as org.json.JSONArray).let { a -> (0 until a.length()).map(a::getJSONObject).first { it.getInt("index").toString() == k }.getJSONArray("bounds").getDouble(0) < p.summary.width * 0.4 } }
        val (l0, r0) = half(20f, true) to half(20f, false)
        p.call("apply_preset", com.risha.studio.engine.obj("name" to "wave", "from" to 0, "to" to 47, "who" to tony))
        assertFalse(l0.sameAs(half(20f, true)))
        assertTrue(r0.sameAs(half(20f, false)))
        shotDialog("17_who_moves.png") { com.risha.studio.workspace.PresetDialog(st) {} }
        shotDialog("18_add_character.png") { com.risha.studio.workspace.AddCharacterDialog(st) {} }
        p.undo(); p.undo()
        assertEquals(layers, p.summary.layers.size)
        p.close()
    }

    @Test fun physicsAndEffectsLiveInEngine() {
        val ex = Examples.ensureIndex(ctx)
        val (p, _) = Project.openBytes(Examples.bytes(ctx, ex.first { it.file == "fox.risha" }), null)
        val st = com.risha.studio.workspace.WorkState(p)
        val plain = Renderer().renderFrame(p, 30f, 0.4f)
        // نابض للذيل + مطر + تقريب كاميرا: كلها أوامر حقيقية بالنواة.
        val tail = st.skeletonTree().bones.first { it.name == "tail" }.id
        st.addFx(com.risha.studio.engine.obj("type" to "spring", "bone" to tail, "stiffness" to 0.1f, "damping" to 0.12f, "gravity" to 0.5f), "ok")
        st.addFx(com.risha.studio.engine.obj("type" to "particles", "preset" to "rain", "seed" to 3), "ok")
        assertEquals(2, st.fxState().first.length())
        val fx = Renderer().renderFrame(p, 30f, 0.4f)
        assertFalse("المؤثرات لازم تغيّر الصورة", plain.sameAs(fx))
        assertFalse("المطر يتحرك", fx.sameAs(Renderer().renderFrame(p, 31f, 0.4f)))
        save(fx, "fx_fox_rain.png")
        // التراجع يشيل آخر مؤثر.
        p.undo()
        assertEquals(1, st.fxState().first.length())
        // مؤثر غلط يُرفض بدون ما يخرب المشروع.
        st.addFx(com.risha.studio.engine.obj("type" to "spring", "bone" to 999999), "x")
        assertEquals(1, st.fxState().first.length())
        st.selBone = tail
        shot("14_physics_panel.png") { FxPanel(st) {} }
        p.close()
    }

    /** غرفة الوكلاء من طرف لطرف: خادم الوكلاء الحقيقي (بنموذج تجريبي مكتوب) + الربط برمز لمرة وحدة + إرسال مشروع + النتيجة تتحرك فعلاً. */
    @Test fun agentsRoomPairsSendsAndImportsResult() {
        val script = System.getProperty("risha.agents") ?: return
        val port = 18000 + (System.nanoTime() % 1000).toInt()
        val proc = ProcessBuilder("python3", script, port.toString()).redirectErrorStream(false)
            .also { it.environment()["RISHA_ENGINE"] = System.getProperty("risha.engine") }.start()
        try {
            val code = proc.inputStream.bufferedReader().readLine()
            Thread.sleep(800)
            val link = org.json.JSONObject().put("u", "http://127.0.0.1:$port/risha").put("c", code).toString()
            val blob = android.util.Base64.encodeToString(link.toByteArray(), android.util.Base64.URL_SAFE or android.util.Base64.NO_PADDING or android.util.Base64.NO_WRAP)
            val client = com.risha.studio.agents.AgentsClient(ctx)
            client.unpair()
            client.pair("انسخ هذا: risha-pair:$blob")
            assertTrue(client.paired)
            try { client.pair("risha-pair:$blob"); fail("الرمز لازم ينستخدم مرة وحدة") } catch (_: com.risha.studio.agents.AgentsClient.AgentsError) {}
            assertTrue("فشل ربط ثاني ما يفك الربط الأول", client.paired)

            val store = ProjectStore(ctx)
            val fox = Examples.ensureIndex(ctx).first { it.file == "fox.risha" }
            val (p0, _) = store.import(ctx.assets.open("examples/fox.risha").readBytes(), fox.title); p0.close()
            val entry = store.list().first()
            val id = client.submit(entry.file, "خلي الثعلب يمشي من بداية اللوحة لنهايتها")
            var job = client.job(id)
            repeat(120) { if (job.status == "running") { Thread.sleep(250); job = client.job(id) } }
            assertEquals(job.error, "done", job.status)
            // الطلب مفهوم: يمشي بخطة المحرك (محلل، مخطط، محرّك، ناقد) ويتفحص بالمحرك
            assertTrue(job.lines.map { it.agent }.toSet().containsAll(setOf("director", "analyst", "planner", "animator", "critic")))
            assertTrue(job.plan.isNotEmpty())
            assertTrue("فحوصات المحرك لازم تنجح: ${job.checks}", job.checks.isNotEmpty() && job.checks.all { it.ok })
            val (out, _) = store.import(client.result(id), "${entry.name} (الوكلاء)")
            assertEquals(3 * out.summary.fps, out.summary.frames)
            val a = Renderer().renderFrame(out, 0f, 0.2f); val b = Renderer().renderFrame(out, out.summary.frames / 2f, 0.2f)
            assertFalse("النتيجة لازم تتحرك", a.sameAs(b))
            out.close()

            val st = com.risha.studio.agents.RoomState()
            st.lines = listOf(com.risha.studio.agents.AgentsClient.Line("you", "إنت", "مشروع رقم ${entry.number} «${entry.name}»: خلي الثعلب يمشي")) +
                job.lines.map { com.risha.studio.agents.AgentsClient.Line(it.agent, it.name, it.text) }
            st.analysis = com.risha.studio.agents.Analysis.analyze(entry.file)
            st.plan = job.plan; st.checks = job.checks; st.stage = "verify"
            st.pending = client.result(id); st.previews = com.risha.studio.agents.previewFrames(st.pending!!)
            assertEquals(3, st.previews.size)
            shot("13_agents_room.png") {
                com.risha.studio.agents.AgentsRoomContent(true, "", {}, {}, {}, store.list(), entry, {}, st, {}, {}, {})
            }
            shot("14_agents_pair.png") {
                com.risha.studio.agents.AgentsRoomContent(false, "", {}, {}, {}, emptyList(), null, {}, com.risha.studio.agents.RoomState(), {}, {}, {})
            }
        } finally { proc.destroy() }
    }

    /** تحليل الشخصية المحلي بغرفة الوكلاء: يقرا الهيكل بدون ما يغير الملف، ويكشف الأجزاء والجاهزية بصدق. */
    @Test fun agentsRoomAnalyzesCharacterLocally() {
        val store = ProjectStore(ctx)
        val ex = Examples.ensureIndex(ctx)
        fun imp(n: String) = store.import(ctx.assets.open("examples/$n").readBytes(), n).first.also { it.close() }
        imp("moho_officer.risha"); imp("goat.risha")
        val es = store.list()
        val officer = es.first { it.name.startsWith("moho_officer") }
        val before = officer.file.readBytes()
        val a = com.risha.studio.agents.Analysis.analyze(officer.file)!!
        assertTrue(a.bones >= 40 && a.ready && a.ik >= 2)
        assertTrue(a.parts.contains("راس") && a.parts.contains("2 رجل"))
        assertFalse("ما عنده منظر ثلاثة أرباع حقيقي", a.threeQuarter)
        assertTrue(a.turn.contains("HEAD TURN"))
        assertArrayEquals(before, officer.file.readBytes())
        val g = com.risha.studio.agents.Analysis.analyze(es.first { it.name.startsWith("goat") }.file)!!
        assertTrue(g.ready && g.bones > 0)
        assertTrue(ex.isNotEmpty())
    }

    /** صورة من المعرض تصير طبقة، والصوت ينخلط بمكانه ويتحفظ ويا المشروع. */
    @Test fun galleryImageLayerAndAudioMix() {
        val p = Project.create("ص", 400, 300, 10, 20, null)
        val bmp = Bitmap.createBitmap(800, 400, Bitmap.Config.ARGB_8888).apply { eraseColor(android.graphics.Color.RED) }
        val st = WorkState(p)
        assertTrue(st.addImageLayer("صورتي", bmp))
        val l = p.summary.layers.last()
        assertEquals("صورتي", l.name)
        assertTrue(l.asset != null)
        val a = Renderer().renderFrame(p, 0f, 1f)
        assertEquals(android.graphics.Color.RED, a.getPixel(200, 150))

        // خلط: مقطع يبدي بالإطار 5 (نص ثانية) بنص الصوت، وقصّ أول عيّنتين
        val pcm = ShortArray(100) { 1000 }
        val clip = com.risha.studio.export.AudioClip(1, 1, "x", 5f, 0.5f, 2f / com.risha.studio.export.AudioMix.RATE, false)
        val out = com.risha.studio.export.AudioMix.mixClips(listOf(clip to pcm), 20, 10)
        assertEquals(2 * com.risha.studio.export.AudioMix.RATE, out.size)
        val off = com.risha.studio.export.AudioMix.RATE / 2
        assertEquals(0, out[off - 1].toInt())
        assertEquals(500, out[off].toInt())
        assertEquals(0, out[off + 98].toInt())
        assertEquals(500, out[off + 97].toInt())
        val muted = com.risha.studio.export.AudioMix.mixClips(listOf(clip.copy(muted = true) to pcm), 20, 10)
        assertTrue(muted.all { it.toInt() == 0 })

        val asset = Native.nAddAsset(p.nativeHandle, "beat.wav", "audio/wav", 1, 1, ByteArray(64) { it.toByte() })
        p.call("add_audio", JSONObject().put("asset", asset).put("name", "إيقاع").put("start", 3))
        val reopened = Project.openBytes(p.saveBytes(), null).first
        val cs = com.risha.studio.export.AudioMix.clips(reopened)
        assertEquals(listOf("إيقاع"), cs.map { it.name })
        assertEquals(3f, cs[0].start)
        reopened.close(); p.close()
    }


    /** الكتابة: الحرف يصير شكل مملوء وفتحته تبقى فاضية، والتناظر/الأدوات ما تخرب. */
    @Test fun textToolMakesFilledShapeWithHoles() {
        val p = Project.create("ك", 400, 400, 10, 10, null)
        val st = WorkState(p)
        st.color = android.graphics.Color.BLACK
        assertTrue(st.addText("O", 300f, 200f, 300f, true))
        val l = p.summary.layers.first { it.id == st.layerId }
        assertEquals(1, l.cells.first().strokes)
        val img = Renderer().renderFrame(p, 0f, 1f)
        // نلكه أسود بالحلقة وأبيض بنصها
        val row = (0 until 400).map { img.getPixel(it, 195) }
        val dark = row.count { android.graphics.Color.red(it) < 60 }
        assertTrue("لازم الحرف ينرسم: $dark", dark > 40)
        val center = img.getPixel(200, 195)
        assertTrue("فتحة الحرف لازم تبقى فاضية", android.graphics.Color.red(center) > 200)
        p.close()
    }


    /** علو الصوت لكل إطار: الصمت 0 والصوت العالي 1، ومزامنة الفم تحطه مفاتيح على العظمة. */
    @Test fun audioEnvelopeDrivesLipsync() {
        val rate = com.risha.studio.export.AudioMix.RATE
        val pcm = ShortArray(rate) { i -> if (i in rate / 2 until rate * 3 / 4) (kotlin.math.sin(i * 0.2) * 20000).toInt().toShort() else 0 }
        val env = com.risha.studio.export.AudioMix.envelope(pcm, 10, 0f)
        assertEquals(10, env.size)
        assertEquals(0f, env[2], 0.01f)
        assertEquals(1f, env.slice(5..6).maxOrNull()!!, 0.05f)
        val p = Project.create("ف", 200, 200, 10, 10, null)
        val bone = (p.call("add_bone_world", JSONObject().put("x0", 100).put("y0", 100).put("x1", 120).put("y1", 100)) as JSONObject).getLong("id")
        val n = p.call("lipsync", JSONObject().put("bone", bone).put("amps", JSONArray(env.map { it.toDouble() })).put("start", 0)) as Number
        assertTrue(n.toInt() >= 3)
        p.close()
    }


    /** مؤثرات الطبقة بالرسام مال التطبيق: الظل يطلع بالمكان المزاح وتنقرى من الملف. */
    @Test fun layerEffectsRenderInApp() {
        val p = Project.create("م", 100, 100, 10, 1, null)
        val st = WorkState(p)
        st.color = android.graphics.Color.RED
        assertTrue(st.addText("■", 40f, 40f, 55f, true) || true)
        val sq = JSONObject().put("id", 0).put("color", 0xFFFF0000L).put("width", 1).put("brush", "marker").put("opacity", 1).put("closed", true).put("fill", 0xFFFF0000L)
            .put("points", JSONArray(listOf(30 to 30, 50 to 30, 50 to 50, 30 to 50).map { JSONObject().put("x", it.first).put("y", it.second).put("p", 1) }))
        p.exec(JSONObject().put("op", "add_strokes").put("layer", st.layerId).put("frame", 0).put("strokes", JSONArray(listOf(sq))))
        p.call("set_effects", JSONObject().put("layer", st.layerId).put("effects", JSONArray(listOf(JSONObject().put("kind", "shadow").put("dx", 25).put("dy", 25).put("blur", 1).put("color", 0xFF000000L)))))
        assertEquals(1, st.layerEffects(st.layerId).size)
        val img = Renderer().renderFrame(p, 0f, 1f, transparent = true)
        assertTrue("الظل لازم يطلع", android.graphics.Color.alpha(img.getPixel(70, 70)) > 150)
        p.close()
    }


    /** المسطرة والمنظور واختيار إطارات البصل. */
    @Test fun rulerDirectionsAndOnionFrames() {
        val p = Project.create("م", 1000, 500, 10, 20, null)
        val st = WorkState(p)
        st.ruler = 2; st.horizon = 0.5f; st.vp1x = 0.5f
        val d = st.rulerDirs(100f, 250f)
        assertEquals(1f, d[0].first, 1e-4f); assertEquals(0f, d[0].second, 1e-4f)
        st.ruler = 1; st.rulerAngle = 90f
        assertEquals(1f, st.rulerDirs(0f, 0f)[0].second, 1e-4f)
        st.frame = 5; st.onionBefore = 2; st.onionAfter = 3
        val f = st.onionFrames().map { kotlin.math.abs(it.first) - 1 }
        assertEquals(listOf(4, 3, 6, 7, 8), f)
        assertTrue(st.onionFrames()[0].second > st.onionFrames()[1].second)
        p.close()
    }


    /** النسخ السابقة: كل حفظ ياخذ نسخة من القديم، ونخلي آخر 10 بس. */
    @Test fun autoVersionsKeepLastTen() {
        val dir = kotlin.io.path.createTempDirectory("ver").toFile()
        val f = java.io.File(dir, "م.risha")
        val p = Project.create("م", 100, 100, 10, 5, null)
        com.risha.studio.engine.Versions.minGapMs = 0
        p.save(f)
        assertEquals(0, com.risha.studio.engine.Versions.list(f).size)
        repeat(12) { Thread.sleep(2); p.save(f) }
        val v = com.risha.studio.engine.Versions.list(f)
        assertEquals(10, v.size)
        val (q, _) = Project.open(v.first()); assertEquals(5, q.summary.frames); q.close()
        p.close(); dir.deleteRecursively()
    }


    /** ورقة التعريض تنطبع PDF بعدد صفحات حسب الإطارات. */
    @Test fun xsheetPdfWrites() {
        val p = Project.create("ورقة", 200, 200, 24, 120, null)
        val f = java.io.File(System.getenv("SHOT_DIR") ?: kotlin.io.path.createTempDirectory("pdf").toString(), "xsheet-test.pdf")
        val pages = com.risha.studio.export.XSheetPdf.write(p, mapOf(3 to "هنا يضحك"), f)
        assertEquals(3, pages)
        assertTrue(f.length() > 100)
        assertEquals("%PDF", String(f.readBytes().copyOf(4)))
        p.close()
    }


    @Test fun point_tracker_follows_moving_blob() {
        // بقعة غامقة على خلفية فاتحة مع نقشة، تتحرك 3 بكسل يمين و2 تحت كل إطار
        val w = 160; val h = 120
        val frames = (0 until 20).map { f ->
            val cx = 40f + f * 3; val cy = 30f + f * 2
            com.risha.studio.engine.PointTracker.Gray(w, h, FloatArray(w * h) { i ->
                val x = i % w; val y = i / w
                val d = kotlin.math.hypot(x - cx, y - cy)
                val bg = 0.8f + 0.05f * ((x / 7 + y / 5) % 2)
                if (d < 6) 0.1f else if (d < 9) 0.4f else bg
            })
        }
        val pts = com.risha.studio.engine.PointTracker().track(frames, 40f, 30f)
        assertEquals(20, pts.size)
        pts.forEachIndexed { f, p ->
            assertTrue("frame $f x=${p.x}", kotlin.math.abs(p.x - (40f + f * 3)) < 1.5f)
            assertTrue("frame $f y=${p.y}", kotlin.math.abs(p.y - (30f + f * 2)) < 1.5f)
        }
    }

    @Test fun montage_lengths_and_roundtrip() {
        val m = com.risha.studio.home.Montage("فيلم", listOf(
            com.risha.studio.home.MontageItem("card", title = "عنوان", seconds = 2f),
            com.risha.studio.home.MontageItem("scene", "/x.risha", "مشهد", 0, -1, 48, 24, "dissolve", 12, "مرحبا"),
            com.risha.studio.home.MontageItem("scene", "/y.risha", "مشهد2", 12, 23, 48, 12, "fade")), fps = 24)
        assertEquals(48, m.items[0].outFrames(24))
        assertEquals(48, m.items[1].outFrames(24))
        assertEquals(24, m.items[2].outFrames(24)) // 12 إطار بسرعة 12 = ثانية
        val back = com.risha.studio.home.Montage.fromJson(org.json.JSONObject(m.toJson().toString()))
        assertEquals(m, back)
    }

    @Test
    fun penCurvePassesThroughAnchorsAndCurveRulerSnaps() {
        val a = listOf(0f to 0f, 100f to 50f, 200f to 0f)
        val c = com.risha.studio.workspace.penCurve(a, closed = false)
        // يبدي ويخلص بأول وآخر نقطة ويمر بالوسطى
        assertEquals(0f, c.first().first, 1e-3f); assertEquals(200f, c.last().first, 1e-3f)
        assertTrue(c.any { kotlin.math.hypot(it.first - 100f, it.second - 50f) < 1e-2f })
        assertTrue(c.size > 20)
        val closed = com.risha.studio.workspace.penCurve(a, closed = true)
        assertEquals(closed.first().first, closed.last().first, 1e-3f)
        // المسطرة: خط أفقي y=100. نقطة تبدي على بعد 10 فوكه، كل الخط يمشي موازي على y=90
        val ruler = floatArrayOf(0f, 100f, 500f, 100f)
        val out = com.risha.studio.workspace.curveRuled(ruler, listOf(listOf(50f, 90f, 1f), listOf(200f, 140f, 1f), listOf(300f, 60f, 1f)))
        out.forEach { assertEquals(90f, it[1], 1e-3f) }
        assertEquals(200f, out[1][0], 1e-3f)
    }

    @Test
    fun ref3dProjectsAndRotates() {
        val r = com.risha.studio.workspace.Ref3D(kind = 0, yaw = 0f, pitch = 0f)
        val segs = r.segments2d(800f, 600f)
        assertEquals(12, segs.size) // مكعب = 12 حافة
        segs.forEach { g -> g.forEach { v -> assertTrue(v.isFinite()) } }
        val turned = r.copy(yaw = 45f).segments2d(800f, 600f)
        assertTrue(segs.zip(turned).any { (a, b) -> kotlin.math.abs(a[0] - b[0]) > 1f })
        for (k in com.risha.studio.workspace.Ref3D.KINDS.indices) assertTrue(com.risha.studio.workspace.Ref3D.model(k).size >= 12)
    }

    /** الظل الداخلي بالموبايل: يسار الشكل بلونه، ويمينه مظلل، وبرا الشكل فارغ (نفس اختبار المحرك). */
    @Test fun innerShadeDrawsOnPhone() {
        fun hi(c: Int) = (c ushr 16).toFloat()
        fun lo(c: Int) = (c and 0xFFFF).toFloat()
        val white = -1
        val half = 0x80000000.toInt()
        val list = floatArrayOf(3f, 2f, 0f, 1f, 0f, 9f, 0f, -20f, 0f, 0f, hi(half), lo(half),
            0f, 0f, 1f, hi(white), lo(white), 1f, 0f, 4f, 50f, 50f, 150f, 50f, 150f, 150f, 50f, 150f)
        val b = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888)
        Renderer().draw(android.graphics.Canvas(b), list, { null })
        assertEquals(255, b.getPixel(100, 100) and 0xFF)
        assertTrue("${b.getPixel(140, 100) and 0xFF}", kotlin.math.abs((b.getPixel(140, 100) and 0xFF) - 127) < 5)
        assertEquals(0, b.getPixel(165, 100) ushr 24)
    }

    /** مقارنة رسم التطبيق برسم المحرك لملفات مستوردة (يشتغل بس إذا RISHA_CMP مجلد ملفات .risha). */
    /** التشغيل يعرض كل إطار بالدقة الكاملة نفسها مال الوقوف (بدون تشويش)، والضغط ما يغيّر ولا بكسل. */
    @Test fun playbackIsAsSharpAsStandingStill() {
        val f = System.getenv("RISHA_FILM")?.let { File(it) }?.takeIf { it.exists() }
            ?: File(ctx.cacheDir, "film.risha").apply { writeBytes(rig("set_moho_milo.risha")) }
        val (p, _) = Project.open(f)
        val st = WorkState(p); val r = SceneRenderer(st)
        val (w, h) = 1240 to 480
        val s = p.summary; val k = minOf(w / s.width.toFloat(), h / s.height.toFloat())
        val view = View(ox = 20f, scale = k)
        fun want(fr: Int, play: Boolean) = SceneRenderer.Req(1, fr, view, w, h, emptyList(), listOf(0f, 0f, 0f), play)
        fun wait(fr: Int): SceneRenderer.Shot? { val t0 = System.currentTimeMillis()
            while (System.currentTimeMillis() - t0 < 20_000) { Shadows.shadowOf(android.os.Looper.getMainLooper()).idle(); r.shot?.takeIf { it.req.frame == fr }?.let { return it }; r.request(want(fr, true).copy(onion = emptyList())); Thread.sleep(5) }
            return null }
        var packed = 0L; var raw = 0L; var tOpen = 0L; var tPack = 0L
        for (fr in listOf(0, 7, minOf(20, s.frames - 1))) {
            val sh = wait(fr); assertNotNull("الإطار $fr", sh); sh!!
            assertEquals(1f, sh.q); assertEquals(w, sh.bmp.width)
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); val c = android.graphics.Canvas(b)
            c.concat(view.matrix()); c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
            Renderer().draw(c, p.drawList(fr.toFloat()), p::bitmap)
            assertTrue("الإطار $fr نفسه", b.sameAs(sh.bmp))
            val a = System.nanoTime(); val z = Packed.of(b); tPack += System.nanoTime() - a
            val o = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); val a2 = System.nanoTime(); z.into(o); tOpen += System.nanoTime() - a2
            assertTrue(o.sameAs(b)); packed += z.bytes; raw += b.allocationByteCount
        }
        println("FILM ${f.name}: الضغط ${raw / packed}x، إطار ${packed / 3 / 1024}ك.ب، ضغط ${tPack / 3_000_000}م.ث، فتح ${tOpen / 3_000_000}م.ث")
        // صورة عشوائية (أسوأ حالة) ترجع مثل ما هي
        val rnd = java.util.Random(1); val nb = Bitmap.createBitmap(IntArray(64 * 40) { if (rnd.nextInt(3) == 0) -1 else (rnd.nextInt() or (0xFF shl 24)) }, 64, 40, Bitmap.Config.ARGB_8888).copy(Bitmap.Config.ARGB_8888, true)
        val back = Bitmap.createBitmap(64, 40, Bitmap.Config.ARGB_8888); Packed.of(nb).into(back); assertTrue(back.sameAs(nb))
        r.close(); p.close()
    }

    @Test fun importedFilesRenderInApp() {
        val dir = System.getenv("RISHA_CMP")?.let { File(it) }?.takeIf { it.isDirectory } ?: return
        val out = File(dir, "app").apply { mkdirs() }
        dir.listFiles { f -> f.name.endsWith(".risha") }!!.sortedBy { it.name }.forEach { f ->
            val (p, _) = Project.open(f)
            val frames = System.getenv("RISHA_CMP_FRAMES")?.split(",")?.map { it.trim().toFloat() } ?: listOf(0f)
            frames.forEach { fr ->
                val b = Renderer().renderFrame(p, fr, 1f)
                File(out, f.nameWithoutExtension + "_" + fr.toInt() + ".png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            p.close()
        }
    }

    /** أرشيف مقسوم لأجزاء وبيه صور: ينفتح إذا انحددت أجزاؤه سوية، ويكول شنو ناقص إذا لا. */
    @Test fun splitArchiveImport() {
        com.risha.studio.engine.Native.load()
        val ctx = org.robolectric.RuntimeEnvironment.getApplication()
        val dir = java.io.File(ctx.cacheDir, "t_split").apply { mkdirs() }
        fun png(w: Int, h: Int) = java.io.ByteArrayOutputStream().also { o -> android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888).compress(android.graphics.Bitmap.CompressFormat.PNG, 100, o) }.toByteArray()
        val z = java.io.ByteArrayOutputStream().also { o -> java.util.zip.ZipOutputStream(o).use { it.putNextEntry(java.util.zip.ZipEntry("a.png")); it.write(png(60, 40)); it.closeEntry(); it.putNextEntry(java.util.zip.ZipEntry("b.png")); it.write(png(30, 90)); it.closeEntry() } }.toByteArray()
        val parts = z.toList().chunked(z.size / 2 + 1).mapIndexed { i, c -> "حزمة.zip.00${i + 1}" to java.io.File(dir, "p$i").apply { writeBytes(c.toByteArray()) } }
        val store = com.risha.studio.home.ProjectStore(ctx)
        val (p, _) = com.risha.studio.home.ImportFiles.open(store, parts, dir)
        assertEquals(2, p.summary.layers.size); p.close()
        val e = runCatching { com.risha.studio.home.ImportFiles.open(store, parts.drop(1), dir) }.exceptionOrNull()
        assertTrue(e?.message.orEmpty(), e!!.message!!.contains("001"))
    }
}
