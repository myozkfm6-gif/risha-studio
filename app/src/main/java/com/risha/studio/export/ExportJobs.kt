package com.risha.studio.export

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.IBinder
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.MainActivity
import com.risha.studio.R
import com.risha.studio.engine.Project
import java.io.File

/** تصدير يكمل حتى لو طلعت من التطبيق: خيط مستقل على نسخة من المشروع، وخدمة أمامية تمنع النظام من قتله. */
object ExportJobs {
    data class Done(val file: File?, val uri: Uri?, val format: Format, val note: String?, val error: String?)

    @Volatile var running = false; private set
    var progress by mutableFloatStateOf(0f); private set
    var done by mutableStateOf<Done?>(null)

    /** يرجع false إذا أكو تصدير شغال. */
    fun start(ctx: Context, source: Project, f: Format, frame: Int, scale: Float, transparent: Boolean, to: Reframe?, border: Boolean): Boolean {
        synchronized(this) { if (running) return false; running = true }
        val app = ctx.applicationContext
        val bytes = try { source.saveBytes() } catch (e: Throwable) { running = false; throw e }
        progress = 0f; done = null
        // إذا النظام منع الخدمة (بطارية مقيدة) التصدير يبقى يشتغل والتطبيق مفتوح
        runCatching { val i = Intent(app, ExportService::class.java); if (Build.VERSION.SDK_INT >= 26) app.startForegroundService(i) else app.startService(i) }
        kotlin.concurrent.thread(name = "risha-export") {
            var percent = -1
            val result = try {
                val (copy, _) = Project.openBytes(bytes, null)
                try {
                    val (file, uri) = Exporter.exportTo(app, copy, f, frame, scale, transparent, to, border, null) { p ->
                        progress = p
                        val now = (p * 100).toInt()
                        if (now != percent) { percent = now; notify(app, ONGOING, ongoing(app, now)) }
                    }
                    Done(file, uri, f, Exporter.lastNote, null)
                } finally { copy.close() }
            } catch (e: Throwable) {
                Done(null, null, f, null, if (e is OutOfMemoryError) "الذاكرة ما كفت. جرّب دقة أقل" else e.message ?: e.javaClass.simpleName)
            }
            running = false; done = result
            app.stopService(Intent(app, ExportService::class.java))
            notify(app, FINISHED, note(app).setOngoing(false).setAutoCancel(true)
                .setContentTitle(com.risha.studio.ui.tr(if (result.error == null) "خلص التصدير" else "فشل التصدير"))
                .setContentText(result.error?.let { com.risha.studio.ui.tr(it) } ?: result.file?.name).build())
        }
        return true
    }

    /** طابور: كل صيغة تبدي لما تخلص الي قبلها. */
    fun startQueue(ctx: Context, source: Project, formats: List<Format>, frame: Int) {
        val app = ctx.applicationContext
        if (running || formats.isEmpty()) return
        val bytes = source.saveBytes()
        fun next(i: Int) {
            if (i >= formats.size) return
            val (copy, _) = Project.openBytes(bytes, null)
            val started = try { start(app, copy, formats[i], frame, 1f, false, null, false) } finally { copy.close() }
            if (started) kotlin.concurrent.thread(name = "risha-queue") { while (running) Thread.sleep(200); android.os.Handler(android.os.Looper.getMainLooper()).post { next(i + 1) } }
        }
        next(0)
    }

    private const val CHANNEL = "export"
    const val ONGOING = 41
    private const val FINISHED = 42

    private fun note(ctx: Context): Notification.Builder {
        if (Build.VERSION.SDK_INT >= 26) ctx.getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, "التصدير", NotificationManager.IMPORTANCE_LOW))
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(ctx, CHANNEL) else Notification.Builder(ctx)
        val open = Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        return b.setSmallIcon(R.mipmap.ic_launcher).setContentIntent(PendingIntent.getActivity(ctx, 0, open, PendingIntent.FLAG_IMMUTABLE))
    }

    fun ongoing(ctx: Context, percent: Int): Notification =
        note(ctx).setOngoing(true).setOnlyAlertOnce(true).setContentTitle(com.risha.studio.ui.tr("ريشة دا تصدّر")).setContentText("$percent٪").setProgress(100, percent, false).build()

    private fun notify(ctx: Context, id: Int, n: Notification) { runCatching { ctx.getSystemService(NotificationManager::class.java).notify(id, n) } }
}

class ExportService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        runCatching {
            val n = ExportJobs.ongoing(this, (ExportJobs.progress * 100).toInt())
            if (Build.VERSION.SDK_INT >= 29) startForeground(ExportJobs.ONGOING, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            else startForeground(ExportJobs.ONGOING, n)
        }
        if (!ExportJobs.running) stopSelf()
        return START_NOT_STICKY
    }
    // أندرويد ١٥ يحدد وقت الخدمة: نوقف الخدمة والخيط يكمل ما دام التطبيق عايش
    override fun onTimeout(startId: Int, fgsType: Int) { stopSelf() }
}
