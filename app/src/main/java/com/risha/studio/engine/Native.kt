package com.risha.studio.engine

/** الواجهة الأصلية الضيقة لنواة ريشة (Rust). لا تُستدعى مباشرة؛ استخدم [Project]. */
object Native {
    @Volatile private var loaded = false

    @Synchronized fun load() {
        if (loaded) return
        // اختبارات الحاسوب تحمّل المكتبة المبنية للحاسوب
        val host = System.getProperty("risha.hostlib")
        if (host != null && java.io.File(host).isFile) System.load(host) else System.loadLibrary("risha")
        loaded = true
    }

    @JvmStatic external fun nCreate(name: String, w: Int, h: Int, fps: Int, frames: Int): Long
    @JvmStatic external fun nOpenBytes(data: ByteArray): Long
    @JvmStatic external fun nOpenPath(path: String): Long
    @JvmStatic external fun nFree(h: Long)
    @JvmStatic external fun nLastError(): String
    @JvmStatic external fun nCall(h: Long, method: String, args: String): String
    @JvmStatic external fun nDrawList(h: Long, frame: Float, onlyLayer: Long): FloatArray
    @JvmStatic external fun nBones(h: Long, frame: Float): FloatArray
    @JvmStatic external fun nAddAsset(h: Long, name: String, mime: String, w: Int, hh: Int, data: ByteArray): Long
    @JvmStatic external fun nAsset(h: Long, id: Long): ByteArray
    @JvmStatic external fun nSave(h: Long, path: String): String
    @JvmStatic external fun nSaveBytes(h: Long): ByteArray
    @JvmStatic external fun nCompose(bg: ByteArray, ch: ByteArray, recipe: String): ByteArray
    @JvmStatic external fun nImport(name: String, data: ByteArray): ByteArray
}
