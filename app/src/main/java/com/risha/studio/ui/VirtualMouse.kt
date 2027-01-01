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
 * «الماوس المتحرك»: الإصبع ما يلمس التطبيق مباشرة، يحرك إيد تأشر بعيدة عنه حتى يبقى مكان الشغل مكشوف.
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
        // لازم يسار فوق بالضبط: بالعربي مكان البداية الافتراضي هو اليمين، والكف يتحرك بالإزاحة من مكان البداية
        (a.window.decorView as ViewGroup).addView(l.cursor, android.widget.FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, android.view.Gravity.TOP or android.view.Gravity.LEFT))
        l.visibility = if (on) View.VISIBLE else View.GONE; l.cursor.visibility = l.visibility
        layer = l; host = a
    }

    fun detach(a: Activity) { if (host === a) { layer?.stop(); layer = null; host = null } }

    fun set(value: Boolean) {
        if (value == on) return
        on = value
        layer?.let { if (value) { it.visibility = View.VISIBLE; it.cursor.visibility = View.VISIBLE; it.center(); it.bringToFront(); it.cursor.bringToFront() } else { it.stop(); it.visibility = View.GONE; it.cursor.visibility = View.GONE } }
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

    /** الإيد الي تأشر: View صغيرة فوق كلشي، تتحرك بالإزاحة فقط فما تعيد رسم الشاشة. */
    val cursor = HandCursor(context)

    private fun place() {
        cursor.translationX = cx - cursor.hot; cursor.translationY = cy - cursor.hotY
        cursor.ring = pressed || dragLock
    }

    fun center() {
        if (width == 0) { cx = -1f; cy = -1f } else { cx = width / 2f; cy = height / 2f }
        place(); invalidate()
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
        place()
    }

    private fun lift(action: Int = MotionEvent.ACTION_UP) {
        if (!pressed) return
        pressed = false
        send(action, cx, cy)
        place()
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
                    place()
                    if (pressed) send(MotionEvent.ACTION_MOVE, cx, cy)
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
        place()
    }
}

/** قفاز أبيض يأشر (رسم فكتور، فيبقى واضح بأي دقة). طرف السبابة هو نقطة الضغط. */
class HandCursor(context: Context) : View(context) {
    private class Part(val d: String, val fill: Int, val w: Float)
    private val parts = listOf(
        Part("M134 176 C122 188 118 206 126 218 C132 228 146 230 156 222 L160 190 Z", 0xFFFFFFFF.toInt(), 7f),
        Part("M130 196 C138 194 146 200 147 210 M127 210 C133 206 140 208 144 214", 0, 5f),
        Part("M84 48 C96 38 113 44 121 60 C138 92 152 118 170 136 C180 128 196 126 207 134 C220 126 240 128 248 142 C262 140 276 150 279 162 C296 180 308 208 312 236 C296 232 268 244 250 262 C236 276 232 288 235 298 C216 300 192 300 170 296 C150 298 118 298 102 288 C90 280 88 262 100 250 C112 240 136 246 158 250 C168 240 166 226 156 214 C136 190 108 140 90 104 C78 80 74 58 84 48 Z", 0xFFFFFFFF.toInt(), 7f),
        Part("M205 135 C204 148 210 160 220 168 M247 143 C244 154 248 166 256 174", 0, 6f),
        Part("M170 137 C162 146 160 156 162 164", 0, 5f),
        Part("M212 172 C224 184 232 200 236 214 C226 208 216 192 212 172 Z", 0xFFD5D7DE.toInt(), 0f),
        Part("M248 178 C260 188 270 202 274 216 C263 210 253 196 248 178 Z", 0xFFD5D7DE.toInt(), 0f),
        Part("M106 278 C130 290 170 290 204 286 C180 297 130 297 106 278 Z", 0xFFD5D7DE.toInt(), 0f),
        Part("M314 233 C326 240 324 262 306 284 C286 308 254 324 240 314 C228 304 234 282 252 262 C272 240 300 226 314 233 Z", 0xFFFFFFFF.toInt(), 7f),
        Part("M305 243 C296 268 274 292 247 305", 0, 4f),
    ).map { it to androidx.core.graphics.PathParser.createPathFromPathData(it.d) }
    private val density = resources.displayMetrics.density
    /** حجم المربع بالبكسل ونقطة الضغط داخله. */
    val side = (40 * density).toInt()
    /** الرسم بمربع 360، ونصغره حتى يصير حوالي 34dp. */
    private val unit = 34 * density / 280f
    private val edge = 3 * density
    val hot = edge + (91f - 70f) * unit
    val hotY = edge + (48f - 40f) * unit
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeJoin = Paint.Join.ROUND; strokeCap = Paint.Cap.ROUND }
    var ring = false
        set(v) { if (v != field) { field = v; invalidate() } }

    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension(side, side)
    override fun onDraw(c: Canvas) {
        if (ring) { paint.style = Paint.Style.STROKE; paint.strokeWidth = 2f * density; paint.color = 0xFFFF8A00.toInt(); c.drawCircle(hot, hotY, 3f * density + 2f, paint) }
        c.translate(edge, edge); c.scale(unit, unit); c.translate(-70f, -40f)
        for ((p, path) in parts) {
            if (p.fill != 0) { paint.style = Paint.Style.FILL; paint.color = p.fill; c.drawPath(path, paint) }
            if (p.w > 0f) { paint.style = Paint.Style.STROKE; paint.strokeWidth = p.w * 1.25f; paint.color = 0xFF101014.toInt(); c.drawPath(path, paint) }
        }
    }
}
