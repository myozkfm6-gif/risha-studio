package com.risha.studio.bubble

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.PixelFormat
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.MotionEvent
import android.view.WindowManager
import android.widget.ImageView
import android.widget.Toast
import com.risha.studio.MainActivity
import com.risha.studio.R
import kotlin.math.abs
import kotlin.random.Random

/**
 * فقاعة ريشة: حرف R (شخصية ريشة) عائم فوق كل التطبيقات ويرمش برمشة طبيعية (مفتوح ← نص ← مغمض ← نص ← مفتوح،
 * وأحياناً رمشتين). تشتغل كخدمة أمامية (Foreground Service) حتى تبقى شغالة 24 ساعة، وترجع تشتغل بعد إعادة تشغيل الجهاز.
 * لمسة = يفتح ريشة. سحب = تحريك الفقاعة (تلصق بأقرب حافة). ضغطة مطولة = إيقاف الفقاعة.
 */
object Bubble {
    private fun p(ctx: Context) = ctx.getSharedPreferences("risha", Context.MODE_PRIVATE)
    fun enabled(ctx: Context) = p(ctx).getBoolean("bubble_on", false)
    fun canDraw(ctx: Context) = Build.VERSION.SDK_INT < 23 || Settings.canDrawOverlays(ctx)

    /** يفتح صفحة إذن «الظهور فوق التطبيقات» إذا ما مسموح. */
    fun askPermission(ctx: Context) {
        ctx.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${ctx.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** يشغل أو يطفي الفقاعة ويحفظ الاختيار. يرجع false إذا الإذن ناقص. */
    fun set(ctx: Context, on: Boolean): Boolean {
        if (on && !canDraw(ctx)) { askPermission(ctx); return false }
        p(ctx).edit().putBoolean("bubble_on", on).apply()
        val i = Intent(ctx, BubbleService::class.java)
        if (on) { if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(i) else ctx.startService(i) } else ctx.stopService(i)
        return true
    }

    /** يرجع الفقاعة إذا كانت مفعلة (عند فتح التطبيق أو بعد إعادة التشغيل). */
    fun restore(ctx: Context) { if (enabled(ctx) && canDraw(ctx)) set(ctx, true) }

    /** جدول الرمشة: (إطار، مدة بالملي ثانية). */
    fun blinkPlan(rnd: Random = Random): List<Pair<Int, Long>> {
        val one = listOf(R.drawable.r_half to 55L, R.drawable.r_closed to 95L, R.drawable.r_half to 60L)
        val hold = R.drawable.r_open to (2400L + rnd.nextLong(3200L))
        return if (rnd.nextInt(5) == 0) one + (R.drawable.r_open to 110L) + one + hold else one + hold
    }
}

class BubbleService : Service() {
    private var wm: WindowManager? = null
    private var view: ImageView? = null
    private val h = Handler(Looper.getMainLooper())
    private var plan = ArrayDeque<Pair<Int, Long>>()

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        goForeground()
        if (view == null && Bubble.canDraw(this)) show()
        return START_STICKY
    }

    private fun goForeground() {
        val nm = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) nm.createNotificationChannel(NotificationChannel("bubble", "فقاعة ريشة", NotificationManager.IMPORTANCE_MIN))
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
        val n: Notification = (if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, "bubble") else @Suppress("DEPRECATION") Notification.Builder(this))
            .setSmallIcon(R.drawable.ic_stat_r).setContentTitle(com.risha.studio.ui.tr("ريشة شغالة")).setContentText(com.risha.studio.ui.tr("الفقاعة ظاهرة. اضغطها مطولاً حتى توقفها."))
            .setContentIntent(open).setOngoing(true).build()
        if (Build.VERSION.SDK_INT >= 34) startForeground(7, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) else startForeground(7, n)
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun show() {
        val w = getSystemService(WINDOW_SERVICE) as WindowManager
        val size = (64 * resources.displayMetrics.density).toInt()
        val lp = WindowManager.LayoutParams(
            size, (size * 1381f / 1542f).toInt(),
            if (Build.VERSION.SDK_INT >= 26) WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY else @Suppress("DEPRECATION") WindowManager.LayoutParams.TYPE_PHONE,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            val pr = getSharedPreferences("risha", MODE_PRIVATE)
            x = pr.getInt("bubble_x", resources.displayMetrics.widthPixels - size - 8); y = pr.getInt("bubble_y", resources.displayMetrics.heightPixels / 3)
        }
        val iv = ImageView(this).apply { setImageResource(R.drawable.r_open); scaleType = ImageView.ScaleType.FIT_CENTER; elevation = 6f; contentDescription = "ريشة" }
        var sx = 0f; var sy = 0f; var ox = 0; var oy = 0; var moved = false
        val longPress = Runnable { Toast.makeText(this, com.risha.studio.ui.tr("أُوقفت فقاعة ريشة"), Toast.LENGTH_SHORT).show(); Bubble.set(this, false) }
        iv.setOnTouchListener { _, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { sx = e.rawX; sy = e.rawY; ox = lp.x; oy = lp.y; moved = false; iv.animate().scaleX(0.92f).scaleY(0.92f).setDuration(90).start(); h.postDelayed(longPress, 900) }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - sx; val dy = e.rawY - sy
                    if (abs(dx) + abs(dy) > 12) { moved = true; h.removeCallbacks(longPress) }
                    if (moved) { lp.x = ox + dx.toInt(); lp.y = oy + dy.toInt(); runCatching { w.updateViewLayout(iv, lp) } }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    h.removeCallbacks(longPress); iv.animate().scaleX(1f).scaleY(1f).setDuration(120).start()
                    if (moved) {
                        // تلصق بأقرب حافة
                        val sw = resources.displayMetrics.widthPixels
                        lp.x = if (lp.x + lp.width / 2 < sw / 2) 4 else sw - lp.width - 4
                        runCatching { w.updateViewLayout(iv, lp) }
                        getSharedPreferences("risha", MODE_PRIVATE).edit().putInt("bubble_x", lp.x).putInt("bubble_y", lp.y).apply()
                    } else if (e.actionMasked == MotionEvent.ACTION_UP) {
                        startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
                    }
                }
            }
            true
        }
        runCatching { w.addView(iv, lp) }.onFailure { stopSelf(); return }
        wm = w; view = iv
        tick()
    }

    private fun tick() {
        val v = view ?: return
        if (plan.isEmpty()) plan.addAll(Bubble.blinkPlan())
        val (frame, ms) = plan.removeFirst()
        v.setImageResource(frame)
        h.postDelayed({ tick() }, ms)
    }

    override fun onDestroy() {
        h.removeCallbacksAndMessages(null)
        view?.let { v -> runCatching { wm?.removeView(v) } }
        view = null
        super.onDestroy()
    }
}

/** بعد إعادة تشغيل الجهاز أو تحديث التطبيق: ترجع الفقاعة إذا كانت مفعلة. */
class BubbleBoot : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) { Bubble.restore(ctx) }
}
