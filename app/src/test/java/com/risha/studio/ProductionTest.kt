package com.risha.studio

import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioClip
import com.risha.studio.export.AudioEdit
import com.risha.studio.export.AudioMix
import com.risha.studio.export.Denoise
import com.risha.studio.home.Examples
import com.risha.studio.home.ProjectStore
import com.risha.studio.production.MediaImport
import com.risha.studio.production.ProductionScreen
import com.risha.studio.production.VideoAtlas
import com.risha.studio.workspace.*
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.sin

/** «تحريك وإنتاج»: تعديل الصوت، الخلط، والشاشة نفسها. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi")
class ProductionTest : LabKit() {
    // مُحدّث Compose الافتراضي ينربط بحلقة أول اختبار بـRobolectric ويعلق؛ لكل اختبار واحد جديد
    @OptIn(androidx.compose.ui.InternalComposeUiApi::class)
    @org.junit.Before fun freshRecomposer() = androidx.compose.ui.platform.WindowRecomposerPolicy.setFactory { root ->
        val clock = object : androidx.compose.runtime.MonotonicFrameClock {
            override suspend fun <R> withFrameNanos(onFrame: (Long) -> R): R = kotlin.coroutines.suspendCoroutine { c ->
                android.view.Choreographer.getInstance().postFrameCallback { t -> c.resumeWith(runCatching { onFrame(t) }) }
            }
        }
        root.createLifecycleAwareWindowRecomposer(kotlinx.coroutines.Dispatchers.Main + clock)
    }
    @OptIn(androidx.compose.ui.InternalComposeUiApi::class)
    @org.junit.After fun defaultRecomposer() { androidx.compose.ui.platform.WindowRecomposerPolicy.setFactory(androidx.compose.ui.platform.WindowRecomposerFactory.LifecycleAware) }
    // الرسم يجبر التخطيط، وبدونه شجرة المعاني تبقى قديمة بـRobolectric
    private var shown: androidx.activity.ComponentActivity? = null
    private fun paint() { val v = shown!!.window.decorView; v.draw(android.graphics.Canvas(android.graphics.Bitmap.createBitmap(v.width, v.height, android.graphics.Bitmap.Config.ARGB_8888))) }
    // مبلّغ تغيّر الحالة بـCompose يبقى مربوط بحلقة أول اختبار بـRobolectric؛ نبلّغ يدوياً بعد الضغط
    private fun apply() = androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
    // FileProvider يحفظ مجلد الاختبار السابق
    @org.junit.Before fun freshProvider() { runCatching { val c = androidx.core.content.FileProvider::class.java.getDeclaredField("sCache").apply { isAccessible = true }.get(null) as MutableMap<*, *>; synchronized(c) { c.clear() } } }
    private fun clip(start: Float = 0f, len: Float = 0f, speed: Float = 1f, role: String = "") = AudioClip(1, 1, "x", start, 1f, 0f, false, len = len, speed = speed, role = role)
    private fun tone(seconds: Float, amp: Int = 8000) = ShortArray((seconds * AudioMix.RATE).toInt()) { (amp * sin(it * 2 * Math.PI * 220 / AudioMix.RATE)).toInt().toShort() }
    private fun peak(x: ShortArray, a: Float, b: Float) = ((a * AudioMix.RATE).toInt() until (b * AudioMix.RATE).toInt()).maxOf { abs(x[it].toInt()) }

    @Test fun splitTrimDuplicateRipple() {
        val fps = 24; val file = 10f
        val cut = AudioEdit.split(listOf(clip(start = 24f)), 1, 72f, fps, file)
        assertEquals(2, cut.size); assertEquals(2f, cut[0].len, 0.001f); assertEquals(2f, cut[1].trim, 0.001f); assertEquals(8f, cut[1].len, 0.001f); assertEquals(72f, cut[1].start, 0.001f)
        assertEquals("خارج المقطع ما يقسم", 1, AudioEdit.split(listOf(clip()), 1, 999f, fps, file).size)
        val head = AudioEdit.trimStart(listOf(clip(start = 24f)), 1, 48f, fps, file)[0]
        assertEquals(1f, head.trim, 0.001f); assertEquals("النهاية بمكانها", 24f + 240f, head.start + head.frames(file, fps), 0.01f)
        assertEquals(0f, AudioEdit.trimStart(listOf(head), 1, 0f, fps, file)[0].trim, 0.001f)
        assertEquals(3f, AudioEdit.trimEnd(listOf(clip()), 1, 72f, fps, file)[0].len, 0.001f)
        assertEquals("ما يطول أكثر من الملف", 10f, AudioEdit.trimEnd(listOf(clip()), 1, 9999f, fps, file)[0].len, 0.001f)
        assertEquals(240f, AudioEdit.duplicate(listOf(clip()), 1, fps, file)[1].start, 0.01f)
        val two = listOf(clip(), clip(start = 300f).copy(id = 2))
        assertEquals(60f, AudioEdit.rippleDelete(two, 1, fps, file)[0].start, 0.01f)
        assertEquals("السرعة تقصّر المقطع", 120f, clip(speed = 2f).frames(file, fps), 0.01f)
    }

    @Test fun mixRespectsLengthSpeedFadeAndDucking() {
        val fps = 24
        val cut = AudioMix.mixClips(listOf(clip(len = 1f) to tone(3f)), 72, fps)
        assertTrue(peak(cut, 0.1f, 0.9f) > 7000); assertEquals(0, peak(cut, 1.05f, 2.9f))
        val fast = AudioMix.mixClips(listOf(clip(speed = 2f) to tone(2f)), 72, fps)
        assertTrue(peak(fast, 0.1f, 0.9f) > 6000); assertEquals(0, peak(fast, 1.05f, 2.9f))
        // السرعة ما تغير طبقة الصوت: نفس عدد تقاطعات الصفر بالثانية تقريباً
        fun crossings(x: ShortArray) = (4411 until 39690).count { (x[it] >= 0) != (x[it - 1] >= 0) }
        assertEquals(crossings(tone(1f)).toFloat(), crossings(fast).toFloat(), crossings(tone(1f)) * 0.08f)
        val faded = AudioMix.mixClips(listOf(clip().copy(fadeIn = 1f) to tone(2f)), 48, fps)
        assertTrue(peak(faded, 0f, 0.1f) < 1200); assertTrue(peak(faded, 1.2f, 1.8f) > 7000)
        val ducked = AudioMix.mixClips(listOf(clip(role = "music") to tone(4f, 6000), clip(start = 48f, role = "voice").copy(id = 2, volume = 0.001f) to tone(1f)), 96, fps)
        assertTrue("الكلام واطي كلش ما يخفّض", peak(ducked, 2.3f, 2.8f) > 5000)
        val loud = AudioMix.mixClips(listOf(clip(role = "music") to tone(4f, 6000), clip(start = 48f, role = "voice").copy(id = 2) to ShortArray(AudioMix.RATE) { if (it % 40 < 20) 3000 else -3000 }), 96, fps)
        assertTrue("قبل الكلام الموسيقى كاملة", peak(loud, 0.5f, 1.5f) > 5500)
        assertTrue("وقت الكلام تنخفض: ${peak(loud, 2.3f, 2.8f)}", peak(loud, 2.3f, 2.8f) < 3000 + 2200)
    }

    @Test fun videoAtlasFitsOneTexture() {
        for (n in listOf(1, 24, 120, 240)) for (aspect in listOf(0.5625f, 1f, 1.7778f)) {
            val (w, h, cols) = MediaImport.cell(n, aspect)
            assertTrue("$n $aspect", cols * w <= 4096 && ((n + cols - 1) / cols) * h <= 4096 && h >= 16)
        }
    }

    private fun scene() = ProjectStore(ctx).import(Examples.bytes(ctx, Examples.items.first { it.file == "fox.risha" }), "إنتاج ${System.nanoTime()}").first

    @Test fun screenShowsCharactersTimelineAndSticks() {
        val p = scene()
        p.addCharacter(ctx.assets.open("examples/fox.risha").readBytes())
        AudioMix.add(p, "كلام", "audio/wav", Denoise.wav(tone(1.5f), AudioMix.RATE), 4f)
        AudioMix.add(p, "موسيقى", "audio/wav", Denoise.wav(tone(2.5f, 3000), AudioMix.RATE), 0f)
        AudioMix.set(p, AudioMix.clips(p).map { if (it.name == "موسيقى") it.copy(role = "music") else it })
        val rigs = p.query("rigs", JSONObject()) as JSONArray
        assertTrue("شخصيتين على الأقل: ${rigs.length()}", rigs.length() >= 2)
        val root = rigs.getJSONObject(0).getLong("root")
        p.call("rig_rename", obj("root" to root, "name" to "جمجمة"))
        val bone = rigs.getJSONObject(0).getJSONArray("bones").getLong(1)
        p.call("stick_add", obj("bone" to bone, "x" to 0.8, "y" to 0.35))
        val st = WorkState(p); st.mode = Mode.Animate
        val a = screen { ProductionScreen(st, ToolController(st)) {} }; spin(600); Thread.sleep(600); spin(300)
        shown = a
        snap(a, "production.png")
        fun nodes() = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }
        fun texts() = nodes().flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.joinToString("|") { it.text }
        fun click(label: String) { val n = buttons(a).firstOrNull { it.first.contains(label) } ?: error("ماكو زر «$label» بين: ${texts()}"); n.second.config[SemanticsActions.OnClick].action!!.invoke(); apply(); spin(250); paint(); spin(300); paint() }
        assertTrue(texts(), texts().contains("جمجمة"))
        assertEquals("عظام الشخصية المختارة بس", rigs.getJSONObject(0).getJSONArray("bones").length(), st.boneFilter!!.size)
        assertTrue("حذف تحت العصا", texts().contains("حذف"))
        // زر أيقونة: ينلگي باسمه
        fun icon(label: String) { val n = nodes().first { it.config.getOrNull(SemanticsProperties.ContentDescription)?.contains(label) == true && it.config.getOrNull(SemanticsActions.OnClick) != null }; n.config[SemanticsActions.OnClick].action!!.invoke(); apply(); spin(250); paint(); spin(300); paint() }
        assertFalse("ماكو إيموجي", Regex("[\\x{1F300}-\\x{1FAFF}\\x{2700}-\\x{27BF}]").containsMatchIn(texts()))
        click("عصا لكل العظام"); assertTrue(st.cachedControllers().count { it.kind == "stick" } > 3)
        click("احذف كل العصي"); assertEquals(0, st.cachedControllers().count { it.kind.startsWith("stick") })
        click("الخصائص"); click("قدّام"); click("ورا")
        click("العظام"); spin(100)
        icon("رمش وتنفّس"); spin(200)
        // القوائم تفتح وتنفّذ
        click("عرض"); spin(300)
        // محتوى النافذة المنبثقة ما ينقري بـRobolectric؛ نتأكد إنها انفتحت
        assertTrue("القائمة ما انفتحت", android.view.inspector.WindowInspector.getGlobalWindowViews().any { it.javaClass.simpleName == "PopupLayout" })
        assertEquals("الموجة وطول المقطع من الملف نفسه", AudioMix.RATE * 3 / 2, AudioMix.pcm(ctx, p, AudioMix.clips(p).first { it.name == "كلام" }.asset).size)
        p.close()
    }

    /** من مساحة العمل: الزر يفتح القسم، والتشغيل يمشي الإطارات، والرجوع يرد لمساحة العمل. */
    @Test fun opensFromWorkspaceAndPlays() {
        val p = scene()
        AudioMix.add(p, "كلام", "audio/wav", Denoise.wav(tone(1.5f), AudioMix.RATE), 0f)
        val store = ProjectStore(ctx)
        val a = screen { WorkspaceScreen(p, store, Mode.Animate) {} }; spin(600)
        shown = a
        fun nodes() = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }
        fun texts() = nodes().flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.map { it.text }
        fun click(label: String) {
            apply(); val n = nodes().firstOrNull { it.config.getOrNull(SemanticsProperties.ContentDescription)?.any { d -> d == label } == true && it.config.getOrNull(SemanticsActions.OnClick) != null }
                ?: buttons(a).firstOrNull { it.first.contains(label) }?.second ?: error("ماكو زر «$label»")
            n.config[SemanticsActions.OnClick].action!!.invoke(); apply(); spin(300); paint(); spin(300); paint()
        }
        click("تحريك وإنتاج"); spin(600); apply(); paint(); spin(600)
        assertTrue(texts().toString(), texts().any { it == "الشخصيات" })
        snap(a, "production_workspace.png")
        fun frame() = texts().first { it.startsWith("إطار ") }.removePrefix("إطار ").toInt()
        assertEquals(1, frame())
        click("تشغيل"); spin(900)
        val at = frame(); click("إيقاف")
        assertTrue("ما تحرك التشغيل: $at", at > 1)
        click("إغلاق التحريك والإنتاج"); spin(400)
        assertFalse(texts().contains("الشخصيات"))
        p.close()
    }

    /** تسجيل الحركة بلمس حقيقي: المشهد يشتغل والإصبع تسحب العصا، وتنحفظ مفاتيح بإطارات متعددة وتراجع واحد. */
    @Test fun recordingAStickWritesKeysWhilePlaying() {
        val p = scene()
        val rigs = p.query("rigs", JSONObject()) as JSONArray
        val bone = rigs.getJSONObject(0).getJSONArray("bones").getLong(1)
        val id = (p.call("stick_add", obj("bone" to bone, "x" to 0.5, "y" to 0.4)) as Number).toLong()
        fun keys() = p.summary.tracks.filter { it.targetType == "controller" && it.targetId == id && it.channel == "x" }.sumOf { it.keys.size }
        val a = screen { WorkspaceScreen(p, ProjectStore(ctx), Mode.Animate) {} }; spin(600)
        shown = a
        fun nodes() = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }
        fun click(label: String) {
            apply(); val n = nodes().firstOrNull { it.config.getOrNull(SemanticsProperties.ContentDescription)?.any { d -> d == label } == true && it.config.getOrNull(SemanticsActions.OnClick) != null }
                ?: buttons(a).first { it.first.contains(label) }.second
            n.config[SemanticsActions.OnClick].action!!.invoke(); apply(); spin(300); paint(); spin(300); paint()
        }
        click("تحريك وإنتاج"); spin(600); click("تسجيل الحركة")
        snap(a, "production_stick.png"); spin(200)
        val stick = nodes().first { it.config.getOrNull(SemanticsProperties.ContentDescription)?.any { d -> d.startsWith("عصا ") } == true }
        val r = stick.boundsInRoot; val t = android.os.SystemClock.uptimeMillis()
        fun touch(action: Int, x: Float, y: Float) { val e = android.view.MotionEvent.obtain(t, android.os.SystemClock.uptimeMillis(), action, x, y, 0); a.window.decorView.dispatchTouchEvent(e); e.recycle() }
        touch(android.view.MotionEvent.ACTION_DOWN, r.center.x, r.center.y); spin(100)
        for (i in 1..14) { val w = i * 0.4f; touch(android.view.MotionEvent.ACTION_MOVE, r.center.x + r.width * 0.45f * kotlin.math.cos(w), r.center.y + r.width * 0.45f * kotlin.math.sin(w)); spin(90) }
        touch(android.view.MotionEvent.ACTION_UP, r.center.x + 20f, r.center.y); spin(400)
        assertTrue("مفاتيح التسجيل: ${keys()}", keys() > 5)
        p.undo(); assertEquals("تراجع واحد يشيل التسجيل كله", 0, keys())
        p.close()
    }

    @Test fun videoBecomesMovingLayerWithSound() {
        val p = scene()
        val before = p.summary.layers.size
        val sheet = android.graphics.Bitmap.createBitmap(64, 16, android.graphics.Bitmap.Config.ARGB_8888)
        val v = VideoAtlas(sheet, (0 until 4).map { floatArrayOf(it * 16f, 0f, 16f, 16f) }, (0 until 4).map { it * 2 to it }, 0.33f, false)
        MediaImport.addVideo(p, v, "مقطع", tone(0.33f), 0)
        assertEquals(before + 1, p.summary.layers.size)
        val img = (p.query("image_info", JSONObject()) as JSONArray).getJSONObject(0)
        assertEquals(4, img.getInt("regions")); assertEquals(1, AudioMix.clips(p).size)
        assertTrue(p.drawList(0f).size > 0)
        p.close()
    }
}
