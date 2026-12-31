package com.risha.studio.ui

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.math.hypot
import kotlin.math.min

/**
 * «الماوس المتحرك»: الإصبع ما يلمس التطبيق مباشرة، يحرك سهم أبيض بعيد عنه حتى يبقى مكان الشغل مكشوف.
 *  - سحب: يحرك السهم. إذا الإصبع قريب من السهم يبتعد عنه بالمسافة المختارة (٥ سم بالأساس).
 *  - لمسة: ضغطة بمكان السهم.  لمستين سريعتين: السهم يرجع لنص الشاشة.
 *  - ضغطة مطوّلة ثم حركة: سحب بالزر (رسم، تحريك عظمة، مقبض).
 *  - إصبعين: يمرون للتطبيق مثل العادة (تكبير وتحريك).
 */
object VirtualMouse {
    var on by mutableStateOf(false)
        private set
    private var layer: MouseLayer? = null
    private var host: Activity? = null

    fun attach(a: Activity, forward: (MotionEvent) -> Boolean) {
        val l = MouseLayer(a, forward)
        (a.window.decorView as ViewGroup).addView(l, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        l.visibility = if (on) View.VISIBLE else View.GONE
        layer = l; host = a
    }

    fun detach(a: Activity) { if (host === a) { layer?.stop(); layer = null; host = null } }

    fun set(value: Boolean) {
        if (value == on) return
        on = value
        layer?.let { if (value) { it.visibility = View.VISIBLE; it.center(); it.bringToFront() } else { it.stop(); it.visibility = View.GONE } }
    }

    fun toggle() = set(!on)

    /** true = الماوس أخذ اللمسة. */
    fun dispatch(e: MotionEvent): Boolean = on && layer?.touch(e) == true
}

@SuppressLint("ViewConstructor")
class MouseLayer(context: Context, private val forward: (MotionEvent) -> Boolean) : View(context) {
    private val d = resources.displayMetrics.density
    private val prefs = context.getSharedPreferences("risha", 0)
    private var cx = -1f
    private var cy = -1f
    private var gapCm = prefs.getInt("mouse_gap", 5)
    private var speed = prefs.getFloat("mouse_speed", 1f)
    private var dragLock = false

    private var startX = 0f; private var startY = 0f; private var lastX = 0f; private var lastY = 0f
    private var moving = false
    private var pressed = false
    private var downTime = 0L
    private var passThrough = false
    private var barDown = -1
    private var lastTap = 0L; private var tapX = 0f; private var tapY = 0f
    private val slop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()
    private val bar = Array(6) { RectF() }

    private val hold = Runnable { if (!moving) { press(); performHapticFeedback(HapticFeedbackConstants.LONG_PRESS) } }
    private var clickPending = false
    private val click = Runnable { clickPending = false; tapAt(50L) }
    /** ضغطة منتظرة (ننتظر اللمسة الثانية) تتنفذ هسه بمكان السهم قبل ما يتحرك. */
    private fun flushClick() { if (clickPending) { removeCallbacks(click); click.run() } }
    private var release: Runnable? = null

    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeJoin = Paint.Join.ROUND }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER; color = 0xFFFFFFFF.toInt() }
    private val arrow = Path()

    fun center() {
        if (width == 0) { cx = -1f; cy = -1f } else { cx = width / 2f; cy = height / 2f }
        invalidate()
    }

    fun stop() {
        removeCallbacks(hold); removeCallbacks(click); clickPending = false
        release?.let { removeCallbacks(it); it.run() }
        if (pressed) lift(MotionEvent.ACTION_CANCEL)
        dragLock = false; passThrough = false; moving = false; barDown = -1
    }

    private fun gap(): Float = min(gapCm / 2.54f * resources.displayMetrics.xdpi, min(width, height) * 0.45f)

    private fun send(action: Int, x: Float, y: Float, at: Long = SystemClock.uptimeMillis(), pointer: Int = 0) {
        val props = arrayOf(MotionEvent.PointerProperties().apply { id = pointer; toolType = MotionEvent.TOOL_TYPE_FINGER })
        val coords = arrayOf(MotionEvent.PointerCoords().apply { this.x = x; this.y = y; pressure = 1f; size = 0.1f })
        val e = MotionEvent.obtain(downTime, at, action, 1, props, coords, 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
        forward(e); e.recycle()
    }

    private fun press() {
        if (pressed) return
        release?.let { removeCallbacks(it); it.run() }
        pressed = true; downTime = SystemClock.uptimeMillis()
        send(MotionEvent.ACTION_DOWN, cx, cy, downTime)
        invalidate()
    }

    private fun lift(action: Int = MotionEvent.ACTION_UP) {
        if (!pressed) return
        pressed = false
        send(action, cx, cy)
        invalidate()
    }

    /** ضغطة كاملة بمكان السهم تبقى مضغوطة [ms]. */
    private fun tapAt(ms: Long) {
        press()
        val up = Runnable { release = null; lift() }
        release = up
        postDelayed(up, ms)
    }

    fun touch(e: MotionEvent): Boolean {
        if (cx < 0f) center()
        if (passThrough) {
            forward(e)
            if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) passThrough = false
            return true
        }
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                startX = e.x; startY = e.y; lastX = e.x; lastY = e.y; moving = false
                barDown = bar.indexOfFirst { it.contains(e.x, e.y) }
                if (barDown < 0) postDelayed(hold, 420L)
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                // إصبعين: تكبير وتحريك عادي. نبدي للتطبيق لمسة الإصبع الأول ثم نمرر الباقي مثل ما هو
                removeCallbacks(hold); removeCallbacks(click)
                release?.let { removeCallbacks(it); it.run() }
                if (pressed) lift(MotionEvent.ACTION_CANCEL)
                barDown = -1
                downTime = e.downTime
                send(MotionEvent.ACTION_DOWN, e.getX(0), e.getY(0), e.eventTime, e.getPointerId(0))
                passThrough = true
                forward(e)
            }
            MotionEvent.ACTION_MOVE -> {
                if (barDown >= 0) return true
                if (!moving && hypot(e.x - startX, e.y - startY) > slop) {
                    moving = true
                    removeCallbacks(hold); flushClick()
                    release?.let { removeCallbacks(it); it.run() }
                    if (!pressed) {
                        // السهم ما يبقى جوه الإصبع: يبتعد عنه لفوك ويسار، أو للجهة الثانية يم الحافة
                        val g = gap()
                        if (hypot(cx - e.x, cy - e.y) < g) {
                            val k = g * 0.7071f
                            cx = (if (e.x - k > 0f) e.x - k else e.x + k).coerceIn(0f, width - 1f)
                            cy = (if (e.y - k > 0f) e.y - k else e.y + k).coerceIn(0f, height - 1f)
                        }
                        if (dragLock) press()
                    }
                }
                if (moving || pressed) {
                    cx = (cx + (e.x - lastX) * speed).coerceIn(0f, width - 1f)
                    cy = (cy + (e.y - lastY) * speed).coerceIn(0f, height - 1f)
                    if (pressed) send(MotionEvent.ACTION_MOVE, cx, cy)
                    invalidate()
                }
                lastX = e.x; lastY = e.y
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                removeCallbacks(hold)
                if (barDown >= 0) {
                    if (e.actionMasked == MotionEvent.ACTION_UP && bar[barDown].contains(e.x, e.y)) button(barDown)
                    barDown = -1
                } else if (pressed && release == null) {
                    lift(if (e.actionMasked == MotionEvent.ACTION_UP) MotionEvent.ACTION_UP else MotionEvent.ACTION_CANCEL)
                } else if (!moving && e.actionMasked == MotionEvent.ACTION_UP) {
                    val now = SystemClock.uptimeMillis()
                    if (now - lastTap < 300L && hypot(e.x - tapX, e.y - tapY) < 48 * d) {
                        removeCallbacks(click); clickPending = false; lastTap = 0L; center()
                    } else {
                        lastTap = now; tapX = e.x; tapY = e.y
                        clickPending = true
                        postDelayed(click, 300L)
                    }
                }
                moving = false
            }
        }
        return true
    }

    private fun button(i: Int) {
        removeCallbacks(click)
        when (i) {
            0 -> VirtualMouse.set(false)
            1 -> dragLock = !dragLock
            2 -> tapAt(700L)
            3 -> center()
            4 -> { gapCm = when (gapCm) { 5 -> 3; 3 -> 2; else -> 5 }; prefs.edit().putInt("mouse_gap", gapCm).apply() }
            5 -> { speed = when (speed) { 1f -> 1.6f; 1.6f -> 0.5f; else -> 1f }; prefs.edit().putFloat("mouse_speed", speed).apply() }
        }
        invalidate()
    }

    override fun onDraw(c: Canvas) {
        if (width == 0) return
        if (cx < 0f) { cx = width / 2f; cy = height / 2f }
        // شريط صغير على الحافة اليسرى، ينلمس بالإصبع مباشرة
        val labels = arrayOf(tr("إغلاق"), tr("سحب"), tr("مطوّلة"), tr("للنص"), "$gapCm cm", "×" + if (speed == 1f) "1" else speed.toString())
        val w = 52 * d; val h = min(34 * d, (height - 16 * d) / 6f); val top = (height - h * 6) / 2f
        text.textSize = 10.5f * d
        for (i in 0 until 6) {
            bar[i].set(2 * d, top + i * h, 2 * d + w, top + (i + 1) * h - 2 * d)
            fill.color = if (i == 1 && dragLock) 0xF2DC3A30.toInt() else 0xCC202228.toInt()
            c.drawRoundRect(bar[i], 6 * d, 6 * d, fill)
            c.drawText(labels[i], bar[i].centerX(), bar[i].centerY() + 3.5f * d, text)
        }
        if (pressed || dragLock) {
            line.color = 0xFFFF8A00.toInt(); line.strokeWidth = 2.5f * d
            c.drawCircle(cx, cy, 11 * d, line)
        }
        arrow.rewind()
        arrow.moveTo(cx, cy)
        arrow.lineTo(cx, cy + 25 * d); arrow.lineTo(cx + 6.2f * d, cy + 19.5f * d); arrow.lineTo(cx + 10.5f * d, cy + 29 * d)
        arrow.lineTo(cx + 15 * d, cy + 27 * d); arrow.lineTo(cx + 10.8f * d, cy + 17.8f * d); arrow.lineTo(cx + 18.5f * d, cy + 17.5f * d)
        arrow.close()
        fill.color = 0xFFFFFFFF.toInt(); c.drawPath(arrow, fill)
        line.color = 0xFF111111.toInt(); line.strokeWidth = 1.6f * d; c.drawPath(arrow, line)
    }
}
