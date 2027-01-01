package com.risha.studio

import android.graphics.Bitmap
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
        for (mode in 1..2) {
            ThemePrefs.mode = mode
            for ((name, screen) in listOf<Pair<String, @androidx.compose.runtime.Composable () -> Unit>>(
                "home" to { HomeScreen(store, {}, {}) }, "market" to { MarketScreen(store) })) {
                val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
                act.setContent { RishaTheme { screen() } }
                val loop = Shadows.shadowOf(android.os.Looper.getMainLooper())
                repeat(30) { loop.idleFor(java.time.Duration.ofMillis(100)); Thread.sleep(40) }
                val v = act.window.decorView
                val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
                v.draw(android.graphics.Canvas(b))
                File(dir, "$name-$mode.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
                act.finish()
            }
        }
        ThemePrefs.mode = 0
    }
}
