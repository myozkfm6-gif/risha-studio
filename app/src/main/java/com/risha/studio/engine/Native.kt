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
    @JvmStatic external fun nCastList(h: Long, frame: Float, layers: LongArray): FloatArray
    @JvmStatic external fun nBones(h: Long, frame: Float): FloatArray
    @JvmStatic external fun nAddAsset(h: Long, name: String, mime: String, w: Int, hh: Int, data: ByteArray): Long
    @JvmStatic external fun nAsset(h: Long, id: Long): ByteArray
    @JvmStatic external fun nSave(h: Long, path: String): String
    @JvmStatic external fun nDraft(h: Long, path: String): String
    @JvmStatic external fun nSaveBytes(h: Long): ByteArray
    @JvmStatic external fun nCompose(bg: ByteArray, ch: ByteArray, recipe: String): ByteArray
    /** يضيف شخصية مشروع ثاني للمشهد المفتوح: «ok:json» أو «err:السبب». */
    @JvmStatic external fun nAddCharacter(h: Long, data: ByteArray): String
    @JvmStatic external fun nImport(name: String, data: ByteArray): ByteArray
    /** حزمة بيها أكثر من مشروع (مثل ملفات موهو كثيرة بـzip): كل مشروع (عنوان، بيانات). */
    @JvmStatic external fun nImportMany(name: String, data: ByteArray): ByteArray
    /** من ملفات على القرص: أسماء ومسارات كل وحدة بسطر، و[tmp] مجلد مؤقت للفك. نفس صيغة nImportMany. */
    @JvmStatic external fun nImportPaths(names: String, paths: String, tmp: String): ByteArray
    @JvmStatic external fun nGrainTile(kind: Int): IntArray?
    /** تصدير بلغة محرك ثاني: moho | adobe | blender → ملف بالمسار. يرجع JSON بالملاحظات أو error. */
    @JvmStatic external fun nExport(h: Long, target: String, path: String): String
    @JvmStatic external fun nExportProgress(): Float
    /** رسم حي: صورة (PNG/JPG/WebP) ← مشروع .risha. فاضي = فشل أو إلغاء. */
    @JvmStatic external fun nLiveDraw(name: String, data: ByteArray, opts: String): ByteArray
    /** المرحلة × 10000 + نسبتها بالألف. */
    @JvmStatic external fun nLiveProgress(): Int
    /** 0 كمّل، 1 وگّف مؤقت، 2 ألغِ. */
    @JvmStatic external fun nLiveControl(order: Int)
    fun importMany(name: String, data: ByteArray): List<Pair<String, ByteArray>> = unpack(nImportMany(name, data))
    fun importPaths(files: List<Pair<String, java.io.File>>, tmp: java.io.File): List<Pair<String, ByteArray>> =
        unpack(nImportPaths(files.joinToString("\n") { it.first.replace('\n', ' ') }, files.joinToString("\n") { it.second.path }, tmp.path))
    private fun unpack(b: ByteArray): List<Pair<String, ByteArray>> {
        if (b.isEmpty()) error(nLastError())
        val buf = java.nio.ByteBuffer.wrap(b).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        return List(buf.int) {
            val t = ByteArray(buf.int).also { buf.get(it) }
            val d = ByteArray(buf.int).also { buf.get(it) }
            String(t, Charsets.UTF_8) to d
        }
    }
}
