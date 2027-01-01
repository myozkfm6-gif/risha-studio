package com.risha.studio

import android.graphics.Bitmap
import androidx.compose.foundation.background
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.risha.studio.engine.Native
import com.risha.studio.home.HomeScreen
import com.risha.studio.home.ProjectStore
import com.risha.studio.market.MarketScreen
import com.risha.studio.ui.RishaTheme
import com.risha.studio.ui.ThemePrefs
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** صور الشاشات الخارجية بالفاتح والغامق (تنحفظ إذا SHOT_DIR محدد). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "ar-rIQ-w411dp-h891dp-xhdpi")
class IdentityShotTest {
    @Test fun outerScreens() {
        Native.load()
        val ctx = RuntimeEnvironment.getApplication()
        val store = ProjectStore(ctx)
        val dir = System.getenv("SHOT_DIR") ?: return
        // محتوى منشور تجريبي موقع بمفتاح مؤقت، وصوره محفوظة محلياً
        val dirR = File(ctx.filesDir, "remote").apply { mkdirs() }
        fun art(w: Int, h: Int, color: Int, text: String): String {
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); val c = android.graphics.Canvas(b); c.drawColor(color)
            c.drawText(text, w / 2f, h / 2f, android.graphics.Paint().apply { this.color = -1; textSize = h / 8f; textAlign = android.graphics.Paint.Align.CENTER })
            val o = java.io.ByteArrayOutputStream(); b.compress(Bitmap.CompressFormat.JPEG, 90, o)
            val sha = com.risha.studio.remote.Remote.sha(o.toByteArray()); File(dirR, "$sha.jpg").writeBytes(o.toByteArray()); return sha
        }
        fun ref(sha: String) = """{"path":"img/a.jpg","sha":"$sha"}"""
        val json = """{"seq":1,"banners":[{"id":"p1","place":"popup","freq":"always","img_ar":${ref(art(1080, 1350, 0xFF4D2095.toInt(), "بانر تجريبي"))}},{"id":"h1","place":"home","freq":"always","img_ar":${ref(art(1280, 560, 0xFFD6545E.toInt(), "شريط تجريبي"))}}],"occasions":[{"id":"o1","title_ar":"شخصية الأسبوع","color":"#0F7B6C"}],"items":[{"id":"i1","kind":"lesson","title_ar":"درس المشي","url":"https://example.com"}]}"""
        val k = java.security.KeyPairGenerator.getInstance("EC").apply { initialize(java.security.spec.ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val sig = java.security.Signature.getInstance("SHA256withECDSA").apply { initSign(k.private); update(json.toByteArray()) }.sign()
        val b64 = java.util.Base64.getEncoder()
        check(com.risha.studio.remote.Remote.accept(ctx, (b64.encodeToString(sig) + "\n" + json).toByteArray(), b64.encodeToString(k.public.encoded)))
        com.risha.studio.home.Examples.ensureIndex(ctx)
        for (mode in 1..2) {
            ThemePrefs.mode = mode
            for ((name, screen) in listOf<Pair<String, @androidx.compose.runtime.Composable () -> Unit>>(
                "home" to { HomeScreen(store, {}, {}) }, "market" to { MarketScreen(store) },
                "splash" to { com.risha.studio.splash.SplashScreen(0.6f, null) }, "onboard" to { com.risha.studio.onboarding.OnboardingScreen {} },
                "examples" to { androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.background(com.risha.studio.ui.Brand.Cream)) { com.risha.studio.home.ExampleGridContent(com.risha.studio.home.Examples.items, "", {}, "", {}, com.risha.studio.home.Examples.items.map { it.group }.distinct(), {}, null, ctx) } },
                "video" to { com.risha.studio.film.FilmsTab(store) }, "learn" to { com.risha.studio.learn.LearnScreen {} })) {
                val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
                act.setContent { RishaTheme { screen() } }
                val loop = Shadows.shadowOf(android.os.Looper.getMainLooper())
                repeat(30) { loop.idleFor(java.time.Duration.ofMillis(100)); Thread.sleep(40) }
                val v = act.window.decorView
                val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
                v.draw(android.graphics.Canvas(b))
                // النافذة المنبثقة نافذة ثانية: نصورها وحدها ونسكرها
                org.robolectric.shadows.ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }?.let { d ->
                    val dv = d.window!!.decorView
                    if (dv.width > 0) { val db = Bitmap.createBitmap(dv.width, dv.height, Bitmap.Config.ARGB_8888); dv.draw(android.graphics.Canvas(db)); File(dir, "$name-$mode-popup.png").outputStream().use { db.compress(Bitmap.CompressFormat.PNG, 100, it) } }
                    d.dismiss()
                }
                File(dir, "$name-$mode.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
                act.finish()
            }
        }
        ThemePrefs.mode = 0
    }
}
