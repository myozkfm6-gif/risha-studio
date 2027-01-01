package com.risha.studio

import android.app.NotificationManager
import com.google.android.datatransport.TransportFactory
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import com.risha.studio.push.Push
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** الإشعارات تبدي بدون انهيار والمكتبة تشتغل على البديل الفاضي. يتخطى نفسه إذا ملف Firebase مو موجود. */
@RunWith(RobolectricTestRunner::class)
@org.robolectric.annotation.Config(sdk = [35])
class PushTest {
    @Test fun startsWithStubTransport() {
        val ctx = org.robolectric.RuntimeEnvironment.getApplication()
        assumeTrue(FirebaseApp.getApps(ctx).isNotEmpty() || FirebaseApp.initializeApp(ctx) != null)
        Push.start(ctx)
        assertNotNull(ctx.getSystemService(NotificationManager::class.java).getNotificationChannel(Push.CHANNEL))
        assertNotNull(FirebaseMessaging.getInstance())
        assertFalse(FirebaseMessaging.getInstance().deliveryMetricsExportToBigQueryEnabled())
        assertNotNull(FirebaseApp.getInstance().get(TransportFactory::class.java))
    }
}
