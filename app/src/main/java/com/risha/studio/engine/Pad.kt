package com.risha.studio.engine

import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.math.abs
import kotlin.math.hypot

/** ذراع الألعاب: أندرويد يعرّفها لوحده (بلوتوث أو سلك)، وهنا نوصّل عصيها وأزرارها بمساحة العمل المفتوحة. */
object Pad {
    interface User { fun sticks(lx: Float, ly: Float, rx: Float, ry: Float); fun button(code: Int): Boolean }
    var name by mutableStateOf("")
    var user: User? = null

    fun refresh() { name = InputDevice.getDeviceIds().asSequence().mapNotNull { InputDevice.getDevice(it) }.firstOrNull { isPad(it.sources) }?.name.orEmpty() }
    private fun isPad(s: Int) = s and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD || s and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK

    fun motion(e: MotionEvent): Boolean {
        if (!isPad(e.source) || e.action != MotionEvent.ACTION_MOVE) return false
        val u = user ?: return false
        if (name.isBlank()) refresh()
        val l = dead(e.getAxisValue(MotionEvent.AXIS_X), e.getAxisValue(MotionEvent.AXIS_Y)); val r = dead(e.getAxisValue(MotionEvent.AXIS_Z), e.getAxisValue(MotionEvent.AXIS_RZ))
        u.sticks(l.first, l.second, r.first, r.second); return true
    }
    fun key(e: KeyEvent): Boolean {
        if (e.action != KeyEvent.ACTION_DOWN || e.repeatCount > 0 || !isPad(e.source)) return false
        return user?.button(e.keyCode) ?: false
    }
    /** العصي الرخيصة ما ترجع للصفر بالضبط: أول ١٢٪ ما تنحسب، والباقي يتمدد من الصفر حتى ماكو قفزة. */
    fun dead(x: Float, y: Float): Pair<Float, Float> {
        val d = hypot(x, y); if (d < 0.12f) return 0f to 0f
        val k = ((d.coerceAtMost(1f) - 0.12f) / 0.88f) / d
        return (x * k).let { if (abs(it) < 1e-4f) 0f else it } to (y * k)
    }
}
