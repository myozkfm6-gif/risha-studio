package com.risha.studio.remote

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.google.firebase.FirebaseApp
import com.google.firebase.analytics.FirebaseAnalytics
import com.risha.studio.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/** جلب المحتوى الموقّع وحفظه. يشتغل بدون نت على آخر نسخة محفوظة. */
object Remote {
    var content by mutableStateOf(Content())
        private set
    /** قسم طلبه إشعار أو بانر؛ الشاشة الرئيسية تنتقل إله. */
    var goSection by mutableStateOf<String?>(null)

    private fun dir(ctx: Context) = File(ctx.filesDir, "remote").apply { mkdirs() }

    fun loadCached(ctx: Context, key: String = BuildConfig.PUBLISHER_KEY) {
        val f = File(dir(ctx), "content.signed")
        if (f.isFile) Signed.verify(f.readBytes(), key)?.let { runCatching { content = Signed.parse(it) } }
    }

    /** يقبل الملف إذا توقيعه صحيح ورقمه مو أقدم من الي عدنا (حتى ما يرجع أحد محتوى قديم). */
    fun accept(ctx: Context, file: ByteArray, key: String = BuildConfig.PUBLISHER_KEY): Boolean {
        val c = Signed.verify(file, key)?.let { runCatching { Signed.parse(it) }.getOrNull() } ?: return false
        val prefs = ctx.getSharedPreferences("remote", 0)
        if (c.seq < prefs.getLong("seq", 0)) return false
        File(dir(ctx), "content.signed").writeBytes(file)
        prefs.edit().putLong("seq", c.seq).apply()
        content = c
        return true
    }

    suspend fun refresh(ctx: Context) {
        if (BuildConfig.PUBLISHER_KEY.isBlank()) return
        val bytes = withContext(Dispatchers.IO) { get(BuildConfig.CONTENT_BASE + "content.signed", Signed.MAX) } ?: return
        accept(ctx, bytes)
    }

    fun get(url: String, max: Int): ByteArray? = runCatching {
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000; c.readTimeout = 20_000
        try {
            if (c.responseCode != 200) return null
            c.inputStream.use { input ->
                val out = java.io.ByteArrayOutputStream(); val buf = ByteArray(1 shl 16)
                while (true) { val n = input.read(buf); if (n < 0) break; out.write(buf, 0, n); if (out.size() > max) return null }
                out.toByteArray()
            }
        } finally { c.disconnect() }
    }.getOrNull()

    fun sha(b: ByteArray) = MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }

    /** ملف مذكور بالمحتوى الموقّع: ينزل مرة، ولازم بصمته تطابق. */
    fun file(ctx: Context, ref: FileRef): File? {
        val f = File(dir(ctx), ref.sha + "." + ref.path.substringAfterLast('.'))
        if (f.isFile) return f
        val bytes = get(BuildConfig.CONTENT_BASE + ref.path, 30 * 1024 * 1024) ?: return null
        if (sha(bytes) != ref.sha) return null
        val tmp = File(f.path + ".tmp"); tmp.writeBytes(bytes)
        return f.takeIf { tmp.renameTo(f) }
    }

    /** أحداث الإحصائيات: bv_ شاف البانر، bc_ ضغطه، po_ فتح الإشعار. */
    fun stat(ctx: Context, prefix: String, id: String) {
        val name = prefix + "_" + id.filter { it.isLetterOrDigit() }.take(30)
        if (runCatching { FirebaseApp.getApps(ctx).isNotEmpty() }.getOrDefault(false)) runCatching { FirebaseAnalytics.getInstance(ctx).logEvent(name, Bundle()) }
    }

    fun run(ctx: Context, a: Action) {
        when (a.type) {
            "url" -> if (a.value.startsWith("https://")) runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(a.value)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            "section" -> goSection = a.value
        }
    }

    /** ضغط المستخدم على إشعار. */
    fun fromNotification(ctx: Context, intent: Intent?) {
        val id = intent?.getStringExtra("nid") ?: return
        intent.removeExtra("nid")
        stat(ctx, "po", id)
        run(ctx, Action(intent.getStringExtra("go") ?: "none", intent.getStringExtra("val") ?: ""))
    }
}
