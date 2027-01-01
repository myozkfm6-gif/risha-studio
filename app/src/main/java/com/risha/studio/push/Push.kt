package com.risha.studio.push

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import com.risha.studio.MainActivity
import com.risha.studio.R

/** إشعارات ريشة: الكل مشترك بموضوع all، وموضوع لغته (ar أو en). إذا النسخة مبنية بدون ملف Firebase ما يصير شي. */
object Push {
    const val CHANNEL = "news"

    private fun ready(ctx: Context) = runCatching { FirebaseApp.getApps(ctx).isNotEmpty() }.getOrDefault(false)

    fun start(ctx: Context) {
        if (!ready(ctx)) return
        runCatching {
            ctx.getSystemService(NotificationManager::class.java)
                .createNotificationChannel(NotificationChannel(CHANNEL, com.risha.studio.ui.tr("أخبار ريشة"), NotificationManager.IMPORTANCE_DEFAULT))
            val en = com.risha.studio.ui.Lang.english
            val fm = FirebaseMessaging.getInstance()
            fm.subscribeToTopic("all")
            fm.subscribeToTopic(if (en) "en" else "ar")
            fm.unsubscribeFromTopic(if (en) "ar" else "en")
            fm.subscribeToTopic("t_" + testCode(ctx))
        }
    }

    /** رمز هالجهاز: يكتبه صاحب التطبيق بتطبيق الأدمن حتى يجرب الإشعار على موبايله بس. */
    fun testCode(ctx: Context): String {
        val p = ctx.getSharedPreferences("risha", 0)
        return p.getString("test_code", null) ?: java.security.SecureRandom().let { r -> (1..8).map { "abcdefghijkmnpqrstuvwxyz23456789"[r.nextInt(32)] }.joinToString("") }
            .also { p.edit().putString("test_code", it).apply() }
    }

    fun shouldAsk(ctx: Context) = Build.VERSION.SDK_INT >= 33 && ready(ctx) &&
        !ctx.getSharedPreferences("risha", 0).getBoolean("push_asked", false) &&
        ContextCompat.checkSelfPermission(ctx, android.Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
}

/** من يوصل الإشعار وريشة مفتوحة، أندرويد ما يعرضه وحده: نعرضه إحنا. والضغط عليه يفتح ريشة. */
class PushService : FirebaseMessagingService() {
    override fun onMessageReceived(m: RemoteMessage) {
        val n = m.notification ?: return
        if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(this, android.Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP).apply { m.data.forEach { (k, v) -> if (k == "nid" || k == "go" || k == "val") putExtra(k, v) } }, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        getSystemService(NotificationManager::class.java).notify(
            (m.messageId ?: m.sentTime.toString()).hashCode(),
            NotificationCompat.Builder(this, Push.CHANNEL).setSmallIcon(R.drawable.ic_stat_r).setColor(getColor(R.color.launcher_bg))
                .setContentTitle(n.title).setContentText(n.body).setStyle(NotificationCompat.BigTextStyle().bigText(n.body))
                .setAutoCancel(true).setContentIntent(open).build())
    }
}
