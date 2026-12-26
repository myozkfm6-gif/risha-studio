package com.risha.studio.workspace

import android.app.Activity
import android.view.KeyEvent
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.risha.studio.engine.Pad

/** الذراع يحرّك عصي الشخصية: يسار = العصا المختارة، يمين = الي بعدها. ومن يرجع للوسط ينحفظ مفتاح إذا كنا بوضع التحريك. */
class PadDriver(private val st: WorkState) : Pad.User {
    private val at = arrayOf(Offset.Zero, Offset.Zero)
    private val id = longArrayOf(-1, -1)
    override fun sticks(lx: Float, ly: Float, rx: Float, ry: Float) {
        val c = st.controllerList().filter { it.visible && !it.locked }; if (c.isEmpty()) { st.message = "الشخصية ما بيها عصي تحكم: سوّيها من لوحة العظام"; return }
        val i = c.indexOfFirst { it.id == st.selController }.coerceAtLeast(0)
        one(0, c[i].id, Offset(lx, ly)); if (c.size > 1) one(1, c[(i + 1) % c.size].id, Offset(rx, ry))
    }
    private fun one(k: Int, ctl: Long, p: Offset) {
        if (id[k] != ctl) { id[k] = ctl; at[k] = Offset.Zero }
        if (p == at[k]) return
        val was = at[k]; at[k] = p
        if (p == Offset.Zero) st.releaseController(ctl, if (st.mode == Mode.Animate) was else p) else st.dragController(ctl, p)
    }
    override fun button(code: Int): Boolean {
        val last = st.project.summary.frames - 1
        when (code) {
            KeyEvent.KEYCODE_BUTTON_A -> { st.playing = !st.playing }
            KeyEvent.KEYCODE_BUTTON_B -> st.run { st.project.undo() }
            KeyEvent.KEYCODE_BUTTON_X -> for (k in 0..1) if (at[k] != Offset.Zero) st.releaseController(id[k], at[k])
            KeyEvent.KEYCODE_BUTTON_Y -> { val c = st.controllerList().filter { it.visible }; if (c.isNotEmpty()) st.selController = c[(c.indexOfFirst { it.id == st.selController } + 1) % c.size].id }
            KeyEvent.KEYCODE_BUTTON_L1 -> st.frame = (st.frame - 1).coerceAtLeast(0)
            KeyEvent.KEYCODE_BUTTON_R1 -> st.frame = (st.frame + 1).coerceAtMost(last)
            else -> return false
        }
        return true
    }
}

@Composable
fun PadLink(st: WorkState) = DisposableEffect(st) {
    val d = PadDriver(st); Pad.user = d; Pad.refresh(); onDispose { if (Pad.user === d) Pad.user = null }
}

/** الشاشة النظيفة: بدون أشرطة النظام، وما تنطفي وأنت تبث. */
@Composable
fun CleanScreen(st: WorkState) {
    val act = LocalContext.current as? Activity
    BackHandler { st.clean = false }
    DisposableEffect(Unit) {
        val w = act?.window; val c = w?.let { WindowCompat.getInsetsController(it, it.decorView) }
        w?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON); c?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE; c?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { w?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON); c?.show(WindowInsetsCompat.Type.systemBars()) }
    }
}

object NoInput : CanvasInput {
    override fun down(x: Float, y: Float, p: Float, stylus: Boolean) = false
    override fun move(x: Float, y: Float, p: Float) {}
    override fun up() {}
    override fun cancel() {}
}
