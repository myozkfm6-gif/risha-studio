package com.risha.studio

import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import com.risha.studio.ui.HandCursor
import com.risha.studio.ui.VirtualMouse
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** الماوس المتحرك بواجهة عربية: الكف يبين بمكانه الحقيقي ويتحرك ويا الإصبع لكل الاتجاهات. */
@RunWith(RobolectricTestRunner::class) @Config(sdk = [35], qualifiers = "ar-ldrtl-w800dp-h400dp-land-xhdpi")
class VirtualMouseTest {
    @Test fun cursorFollowsFinger() {
        val a = Robolectric.buildActivity(android.app.Activity::class.java).setup().get()
        a.window.decorView.layoutDirection = View.LAYOUT_DIRECTION_RTL
        VirtualMouse.attach(a) { true }
        VirtualMouse.set(true)
        shadowOf(android.os.Looper.getMainLooper()).idle()
        val root = a.window.decorView as ViewGroup
        val cursor = (0 until root.childCount).map(root::getChildAt).first { it is HandCursor } as HandCursor
        var t = 0L
        fun send(action: Int, x: Float, y: Float) { val e = MotionEvent.obtain(0, t++, action, x, y, 0); VirtualMouse.dispatch(e); e.recycle() }
        send(MotionEvent.ACTION_DOWN, 1500f, 700f)
        val w = root.width; val h = root.height
        fun tip() = (cursor.left + cursor.translationX + cursor.hot) to (cursor.top + cursor.translationY + cursor.hotY)
        assertEquals(w / 2f, tip().first, 1f); assertEquals(h / 2f, tip().second, 1f)
        send(MotionEvent.ACTION_MOVE, 1400f, 650f)
        val a1 = tip()
        send(MotionEvent.ACTION_MOVE, 1300f, 600f)
        val a2 = tip()
        assertEquals(-100f, a2.first - a1.first, 1f); assertEquals(-50f, a2.second - a1.second, 1f)
        send(MotionEvent.ACTION_MOVE, 1500f, 700f)
        assertEquals(200f, tip().first - a2.first, 1f)
        assertTrue(tip().first in 0f..w.toFloat())
        send(MotionEvent.ACTION_UP, 1500f, 700f)
        VirtualMouse.set(false); VirtualMouse.detach(a)
    }
}
