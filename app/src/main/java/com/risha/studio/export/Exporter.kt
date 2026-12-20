package com.risha.studio.export

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

enum class Format(val label: String, val ext: String, val mime: String) {
    Png("صورة PNG للإطار الحالي", "png", "image/png"),
    PngSeq("تسلسل PNG (ملف ZIP)", "zip", "application/zip"),
    Gif("GIF متحرك", "gif", "image/gif"),
    Mp4("فيديو MP4", "mp4", "video/mp4"),
    Risha("ملف مشروع .risha", "risha", "application/octet-stream"),
}

/** التصدير الحقيقي: نفس الراسم المستخدم في المعاينة، يُحفظ في معرض/تنزيلات الجهاز. */
object Exporter {
    fun exportTo(ctx: Context, p: Project, f: Format, frame: Int, scale: Float, transparent: Boolean, progress: (Float) -> Unit): Pair<File, Uri?> {
        val s = p.summary
        val out = File(ctx.cacheDir, "export").apply { mkdirs() }
        val base = s.name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "risha" }
        val file = File(out, "$base.${f.ext}")
        val r = Renderer()
        when (f) {
            Format.Png -> r.renderFrame(p, frame.toFloat(), scale, transparent).also { b -> file.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; b.recycle() }
            Format.PngSeq -> ZipOutputStream(file.outputStream()).use { z ->
                for (i in 0 until s.frames) {
                    val b = r.renderFrame(p, i.toFloat(), scale, transparent)
                    z.putNextEntry(ZipEntry("%s_%04d.png".format(base, i)))
                    b.compress(Bitmap.CompressFormat.PNG, 100, z); z.closeEntry(); b.recycle()
                    progress((i + 1f) / s.frames)
                }
            }
            Format.Gif -> {
                val g = GifWriter(file, (100 / s.fps).coerceAtLeast(2))
                try {
                    for (i in 0 until s.frames) { val b = r.renderFrame(p, i.toFloat(), scale); g.frame(b); b.recycle(); progress((i + 1f) / s.frames) }
                } finally { g.close() }
            }
            Format.Mp4 -> {
                // المرمّز يحتاج أبعاداً زوجية
                val w = ((s.width * scale).toInt() / 2 * 2).coerceAtLeast(2)
                val h = ((s.height * scale).toInt() / 2 * 2).coerceAtLeast(2)
                val m = Mp4Writer(file, w, h, s.fps)
                try {
                    m.start()
                    for (i in 0 until s.frames) {
                        val b0 = r.renderFrame(p, i.toFloat(), scale)
                        val b = if (b0.width != w || b0.height != h) Bitmap.createScaledBitmap(b0, w, h, true).also { b0.recycle() } else b0
                        m.frame(b); b.recycle(); progress((i + 1f) / s.frames)
                    }
                    m.finish()
                } finally { m.release() }
            }
            Format.Risha -> file.writeBytes(p.saveBytes())
        }
        progress(1f)
        return file to publish(ctx, file, f)
    }

    /** ينسخ الملف إلى المعرض (صور/فيديو) أو التنزيلات عبر MediaStore. */
    private fun publish(ctx: Context, file: File, f: Format): Uri? {
        if (Build.VERSION.SDK_INT < 29) return null
        val (coll, dir) = when (f) {
            Format.Png, Format.Gif -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_PICTURES
            Format.Mp4 -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_MOVIES
            else -> MediaStore.Downloads.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_DOWNLOADS
        }
        val cv = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, f.mime)
            put(MediaStore.MediaColumns.RELATIVE_PATH, "$dir/Risha")
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val cr = ctx.contentResolver
        val uri = cr.insert(coll, cv) ?: return null
        cr.openOutputStream(uri)!!.use { o -> file.inputStream().use { it.copyTo(o) } }
        cv.clear(); cv.put(MediaStore.MediaColumns.IS_PENDING, 0)
        cr.update(uri, cv, null, null)
        return uri
    }
}
