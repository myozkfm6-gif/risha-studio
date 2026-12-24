package com.risha.studio.perform

import android.content.Context
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/** نماذج فهم الوجه والجسم: تنزل مرة وحدة من موقعها الرسمي وتنحفظ بالجهاز، وبعدها تشتغل بدون نت. */
enum class Model(val file: String, val label: String, val bytes: Long, private val url: String, private val sha: String) {
    Face("face_landmarker.task", "قارئ الوجه", 3_758_596,
        "https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task",
        "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff"),
    Pose("pose_landmarker_lite.task", "قارئ الجسم", 5_777_746,
        "https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task",
        "59929e1d1ee95287735ddd833b19cf4ac46d29bc7afddbbf6753c459690d574a"),
    Hand("hand_landmarker.task", "قارئ الأصابع", 7_819_105,
        "https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task",
        "fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1");

    private fun at(ctx: Context) = File(File(ctx.filesDir, "models").apply { mkdirs() }, file)
    fun ready(ctx: Context) = at(ctx).length() == bytes
    fun load(ctx: Context): java.nio.ByteBuffer = at(ctx).readBytes().let { b -> java.nio.ByteBuffer.allocateDirect(b.size).put(b).apply { rewind() } }

    /** تنزيل ويا فحص البصمة: ملف ناقص أو مغيّر ما ينقبل. ينادى من خيط خلفي. */
    fun download(ctx: Context, progress: (Float) -> Unit) {
        val out = at(ctx); val tmp = File(out.path + ".part")
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 20_000; c.readTimeout = 30_000
        try {
            if (c.responseCode != 200) error("الموقع رد ${c.responseCode}")
            val md = MessageDigest.getInstance("SHA-256"); var got = 0L
            c.inputStream.use { i -> tmp.outputStream().use { o ->
                val b = ByteArray(64 * 1024)
                while (true) { val n = i.read(b); if (n < 0) break; o.write(b, 0, n); md.update(b, 0, n); got += n; if (got > bytes) error("حجم الملف غلط"); progress(got.toFloat() / bytes) }
            } }
            if (md.digest().joinToString("") { "%02x".format(it) } != sha) error("الملف وصل ناقص، جرب مرة ثانية")
            if (!tmp.renameTo(out)) { tmp.copyTo(out, true); tmp.delete() }
        } finally { c.disconnect(); tmp.delete() }
    }
}
