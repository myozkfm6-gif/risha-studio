package com.risha.studio.engine

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import java.io.File

/**
 * سجل الانهيارات: إذا ريشة طاحت، السبب ينكتب بملف محلي جوه التطبيق، وبالفتحة الجاية نعرض على المستخدم يشاركه.
 * ما ينرسل أي شي من نفسه.
 */
object CrashLog {
    private const val MAX = 60_000
    private fun dir(c: Context) = File(c.filesDir, "crash").apply { mkdirs() }
    fun file(c: Context) = File(dir(c), "risha-crash.txt")

    private fun head(c: Context): String {
        val v = runCatching { c.packageManager.getPackageInfo(c.packageName, 0).versionName }.getOrNull()
        val r = Runtime.getRuntime()
        return "ريشة $v\n${Build.MANUFACTURER} ${Build.MODEL} — أندرويد ${Build.VERSION.RELEASE} (${Build.VERSION.SDK_INT})\n" +
            "الذاكرة ${(r.totalMemory() - r.freeMemory()) / 1048576}/${r.maxMemory() / 1048576} م.ب\n\n"
    }

    fun write(c: Context, thread: String, e: Throwable) {
        file(c).writeText((head(c) + "الخيط: $thread\n" + e.stackTraceToString()).take(MAX))
    }

    @Volatile private var on = false
    fun install(c: Context) {
        if (on) return
        on = true
        val app = c.applicationContext
        val old = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            runCatching { write(app, t.name, e) }
            old?.uncaughtException(t, e)
        }
        kotlin.concurrent.thread(name = "risha-exits") { runCatching { lastExit(app) } }
    }

    /** التعليق وانهيار المكتبات ونقص الذاكرة ما يوصلون لكود كوتلن؛ أندرويد 11 وفوق يحچيلنا عنهم بالفتحة الجاية. */
    private fun lastExit(c: Context) {
        if (Build.VERSION.SDK_INT < 30) return
        val p = c.getSharedPreferences("crash", 0)
        val seen = p.getLong("seen", 0L)
        val x = c.getSystemService(ActivityManager::class.java)?.getHistoricalProcessExitReasons(c.packageName, 0, 4)?.firstOrNull() ?: return
        if (x.timestamp <= seen) return
        p.edit().putLong("seen", x.timestamp).apply()
        if (file(c).exists()) return
        val why = when (x.reason) {
            ApplicationExitInfo.REASON_ANR -> "التطبيق علّق"
            ApplicationExitInfo.REASON_CRASH_NATIVE -> "انهيار بالمحرك"
            ApplicationExitInfo.REASON_LOW_MEMORY -> if (x.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND) "الذاكرة خلصت" else return
            else -> return
        }
        val trace = if (x.reason == ApplicationExitInfo.REASON_ANR) runCatching { x.traceInputStream?.bufferedReader()?.use { r -> val b = CharArray(MAX); val n = r.read(b); if (n > 0) String(b, 0, n) else "" } }.getOrNull().orEmpty() else ""
        file(c).writeText((head(c) + "$why\n${x.description.orEmpty()}\nالذاكرة وقتها ${x.rss / 1024} م.ب\n\n$trace").take(MAX))
    }
}
