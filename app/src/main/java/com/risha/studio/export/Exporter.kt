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
    Sprite("ورقة إطارات للألعاب (PNG)", "png", "image/png"),
    Timelapse("فيديو مسرّع لطريقة الرسم (MP4)", "mp4", "video/mp4"),
    Gif("GIF متحرك", "gif", "image/gif"),
    Mp4("فيديو MP4", "mp4", "video/mp4"),
    Game("حزمة ألعاب: صورة وحدة + JSON وGodot (ZIP شفاف)", "zip", "application/zip"),
    Sticker("ملصق تيليجرام ثابت (WebP شفاف 512)", "webp", "image/webp"),
    WebmClear("فيديو بخلفية شفافة (WebM) للمونتاج", "webm", "video/webm"),
    StickerVideo("ملصق تيليجرام متحرك (WebM شفاف، 3 ثواني)", "webm", "video/webm"),
    Risha("ملف مشروع .risha", "risha", "application/octet-stream"),
    Apng("صورة متحركة APNG (شفافة)", "png", "image/png"),
    Gltf("نموذج glTF بالعظام والحركة (.glb)", "glb", "model/gltf-binary"),
    // لغات المحركات الثانية (المحرك يكتبها: native/core/src/exchange.rs)
    Moho("ملف موهو .moho (يفتح بـ Moho)", "moho", "application/zip"),
    /** الملف الأصلي الي انستورد من موهو، يرجع بعظامه وحركة ريشة (native/core/src/import/moho_back.rs). */
    MohoRig("ملف موهو الأصلي بعظامه + حركتك من ريشة", "moho", "application/zip"),
    /** هيكل موهو حقيقي مبني من عظام ريشة (native/core/src/moho_bones.rs). */
    MohoBones("ملف موهو .moho بالعظام والحركة وعصي التحكم", "moho", "application/zip"),
    /** إضافة Lua + بيانات الشخصية: موهو يبني الملف بنفسه (native/core/src/moho_lua.rs). */
    MohoLua("إضافة موهو 15 وما تحت + ملف الشخصية (ZIP)", "zip", "application/zip"),
    Adobe("حزمة أدوبي: صور SVG لكل إطار + حركة Lottie (After Effects)", "zip", "application/zip"),
    Blender("سكربت بلندر .py (يبني رسم Grease Pencil بحركته)", "py", "text/x-python"),
}

/** التصدير الحقيقي: نفس الراسم المستخدم في المعاينة، يُحفظ في معرض/تنزيلات الجهاز. */
object Exporter {
    /** ملاحظة لآخر تصدير (مثلاً: الجهاز ما يدعم 4K فنزّلنا الدقة). */
    @Volatile var lastNote: String? = null

    /** أكبر مقاس يقبله مرمّز H.264 بالجهاز بنفس النسبة (يرجع نفس المقاس إذا مدعوم). */
    fun fitEncoder(w0: Int, h0: Int): Pair<Int, Int> {
        val caps = runCatching {
            android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS).codecInfos.filter { it.isEncoder && it.supportedTypes.any { t -> t.equals("video/avc", true) } }
                .map { it.getCapabilitiesForType("video/avc").videoCapabilities }
        }.getOrDefault(emptyList())
        if (caps.isEmpty()) return w0 to h0
        var w = w0 / 2 * 2; var h = h0 / 2 * 2
        repeat(40) {
            if (caps.any { c -> runCatching { c.isSizeSupported(w, h) }.getOrDefault(false) }) return w to h
            w = (w * 0.9f).toInt() / 2 * 2; h = (h * 0.9f).toInt() / 2 * 2
        }
        return w0 / 2 * 2 to h0 / 2 * 2
    }

    /**
     * حقوق ريشة: شارة صغيرة مرتبة بأسفل كل صورة وفيديو يطلع من التطبيق (أيقونة الديك + «صُنع بريشة»).
     * مرسومة على نسخة من الإطار، والمشروع نفسه ما يتغير.
     */
    /** علامة ريشة: حرف R (شخصية ريشة) صغير بالزاوية السفلى مع اسم ريشة بخط صغير. بلا شريط ولا خلفية. */
    fun watermark(ctx: Context, src: Bitmap): Bitmap {
        val b = if (src.isMutable) src else src.copy(Bitmap.Config.ARGB_8888, true).also { src.recycle() }
        val c = android.graphics.Canvas(b)
        val unit = minOf(b.width, b.height).toFloat()
        val h = (unit * 0.085f).coerceAtLeast(22f)
        val margin = h * 0.28f
        val tp = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xE6FFFFFF.toInt(); textSize = h * 0.24f; typeface = android.graphics.Typeface.create(android.graphics.Typeface.DEFAULT, android.graphics.Typeface.BOLD)
            textAlign = android.graphics.Paint.Align.CENTER; setShadowLayer(h * 0.05f, 0f, h * 0.02f, 0x80000000.toInt())
        }
        runCatching {
            val d = androidx.core.content.ContextCompat.getDrawable(ctx, com.risha.studio.R.drawable.r_open_hd)!!
            val w = h * d.intrinsicWidth / d.intrinsicHeight.coerceAtLeast(1)
            val x1 = b.width - margin; val x0 = x1 - w
            val ty = b.height - margin
            val iy1 = ty - tp.textSize * 1.05f
            d.alpha = 235
            d.setBounds(x0.toInt(), (iy1 - h).toInt(), x1.toInt(), iy1.toInt()); d.draw(c)
            c.drawText("Risha", (x0 + x1) / 2f, ty - tp.descent() * 0.3f, tp)
        }
        return b
    }

    fun exportTo(ctx: Context, p: Project, f: Format, frame: Int, scale: Float, transparent: Boolean, to: Reframe? = null, border: Boolean = true, who: String? = null, progress: (Float) -> Unit): Pair<File, Uri?> {
        val s = p.summary
        val out = File(ctx.cacheDir, "export").apply { mkdirs() }
        val base = s.name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "risha" }
        val file = File(out, when (f) { Format.Sprite -> "${base}_sheet.png"; Format.Timelapse -> "${base}_timelapse.mp4"; Format.Adobe -> "${base}_adobe.zip"; Format.MohoLua -> "${base}_moho_plugin.zip"; Format.Game -> "${base}_game.zip"; Format.Blender -> "${base}_blender.py"; else -> "$base.${f.ext}" })
        val r = Renderer()
        lastNote = null
        when (f) {
            Format.Sticker -> { com.risha.studio.export.Sticker.still(p, frame.toFloat(), border, who, file); lastNote = "بتيليجرام: افتح بوت ‎@Stickers‎ واكتب ‎/newpack‎ وارسله كملف. (${file.length() / 1024} كيلوبايت)" }
            Format.WebmClear -> lastNote = com.risha.studio.export.Sticker.alphaVideo(p, scale, file, progress)
            Format.StickerVideo -> lastNote = com.risha.studio.export.Sticker.video(p, frame, border, who, file, progress)
            Format.Png -> watermark(ctx, r.renderFrame(p, frame.toFloat(), scale, transparent)).also { b -> file.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; b.recycle() }
            Format.PngSeq -> ZipOutputStream(file.outputStream()).use { z ->
                for (i in 0 until s.frames) {
                    val b = r.renderFrame(p, i.toFloat(), scale, transparent)
                    z.putNextEntry(ZipEntry("%s_%04d.png".format(base, i)))
                    b.compress(Bitmap.CompressFormat.PNG, 100, z); z.closeEntry(); b.recycle()
                    progress((i + 1f) / s.frames)
                }
            }
            Format.Sprite -> {
                // ورقة إطارات (Sprite Sheet): كل الإطارات بشبكة بصورة وحدة بخلفية شفافة، مثل brainIMATE
                val n = s.frames
                val cols = kotlin.math.ceil(kotlin.math.sqrt(n.toDouble())).toInt().coerceAtLeast(1)
                val rows = (n + cols - 1) / cols
                // ما نعبر 8192 بكسل بأي جهة (حد أغلب كروت الشاشة والمحركات)
                val fit = minOf(1f, 8192f / (s.width * scale * cols), 8192f / (s.height * scale * rows))
                val fs = scale * fit
                val cw = maxOf(1, (s.width * fs).toInt()); val ch = maxOf(1, (s.height * fs).toInt())
                val sheet = Bitmap.createBitmap(cw * cols, ch * rows, Bitmap.Config.ARGB_8888)
                val c = android.graphics.Canvas(sheet)
                for (i in 0 until n) {
                    val b = r.renderFrame(p, i.toFloat(), fs, true)
                    c.drawBitmap(b, null, android.graphics.Rect((i % cols) * cw, (i / cols) * ch, (i % cols + 1) * cw, (i / cols + 1) * ch), null)
                    b.recycle(); progress((i + 1f) / n)
                }
                file.outputStream().use { sheet.compress(Bitmap.CompressFormat.PNG, 100, it) }
                sheet.recycle()
                lastNote = "الورقة: $n إطار بشبكة ${cols}×$rows، كل إطار ${cw}×$ch بكسل، بسرعة ${s.fps} إطار بالثانية"
            }
            Format.Game -> lastNote = GamePack.write(p, base, file, scale, progress)
            Format.Gif -> {
                val g = GifWriter(file, (100 / s.fps).coerceAtLeast(2))
                try {
                    for (i in 0 until s.frames) { val b = watermark(ctx, r.renderFrame(p, i.toFloat(), scale)); g.frame(b); b.recycle(); progress((i + 1f) / s.frames) }
                } finally { g.close() }
            }
            Format.Mp4 -> {
                // المرمّز يحتاج أبعاداً زوجية
                val (w, h) = if (to != null) fitEncoder(to.w, to.h) else fitEncoder(((s.width * scale).toInt() / 2 * 2).coerceAtLeast(2), ((s.height * scale).toInt() / 2 * 2).coerceAtLeast(2))
                val framer = to?.let { Framer(p, it, w, h) }
                lastNote = if (w < (to?.w ?: ((s.width * scale).toInt() / 2 * 2))) "جهازك ما يدعم هالدقة بالفيديو، فطلع بأعلى دقة يقدر عليها: ${w}×$h" else null
                val drawScale = scale * w / ((s.width * scale).toInt() / 2 * 2).coerceAtLeast(2)
                // معدل بت عالي حتى الخطوط تبقى حادة (≈0.3 بت لكل بكسل بالإطار)
                val m = Mp4Writer(file, w, h, s.fps, bitrate = (w.toLong() * h * s.fps * 3 / 10).toInt().coerceIn(4_000_000, 80_000_000))
                try {
                    runCatching { AudioMix.mix(ctx, p) }.getOrNull()?.let { m.setAudio(it, AudioMix.RATE) }
                    m.start()
                    for (i in 0 until s.frames) {
                        val b0 = framer?.frame(i) ?: r.renderFrame(p, i.toFloat(), drawScale)
                        val b = watermark(ctx, if (b0.width != w || b0.height != h) Bitmap.createScaledBitmap(b0, w, h, true).also { b0.recycle() } else b0)
                        m.frame(b); b.recycle(); progress((i + 1f) / s.frames)
                    }
                    m.finish()
                } finally { m.release() }
            }
            Format.Timelapse -> {
                // تايم لابس: الإطار الحالي ينبني خط خط بترتيب الرسم، وبالأخير يوكف ثانيتين
                val ids = (p.call("timelapse_steps", org.json.JSONObject().put("frame", frame), touch = false) as org.json.JSONArray).let { a -> (0 until a.length()).map { a.getLong(it) } }
                if (ids.isEmpty()) throw IllegalStateException("هالإطار ما بيه رسم")
                val (w, h) = fitEncoder(((s.width * scale).toInt() / 2 * 2).coerceAtLeast(2), ((s.height * scale).toInt() / 2 * 2).coerceAtLeast(2))
                val drawScale = scale * w / ((s.width * scale).toInt() / 2 * 2).coerceAtLeast(2)
                val fps = 24
                val per = maxOf(1, (ids.size + 239) / 240) // أطول شي ~10 ثواني بناء
                val steps = (ids.indices step per).map { ids[minOf(it + per - 1, ids.size - 1)] }
                val m = Mp4Writer(file, w, h, fps, bitrate = (w.toLong() * h * fps * 3 / 10).toInt().coerceIn(4_000_000, 80_000_000))
                try {
                    m.start()
                    val total = steps.size + fps * 2
                    for (i in 0 until total) {
                        p.call("set_reveal", org.json.JSONObject().put("max", steps[minOf(i, steps.size - 1)]), touch = false)
                        val b0 = r.renderFrame(p, frame.toFloat(), drawScale)
                        val b = watermark(ctx, if (b0.width != w || b0.height != h) Bitmap.createScaledBitmap(b0, w, h, true).also { b0.recycle() } else b0)
                        m.frame(b); b.recycle(); progress((i + 1f) / total)
                    }
                    m.finish()
                } finally { p.call("set_reveal", org.json.JSONObject(), touch = false); m.release() }
                lastNote = "انبنى الرسم من ${ids.size} خط"
            }
            Format.Risha -> file.writeBytes(p.saveBytes())
            Format.Apng -> ApngWriter(file, s.frames, s.fps).use { a ->
                for (i in 0 until s.frames) {
                    val b = r.renderFrame(p, i.toFloat(), scale, true)
                    val png = java.io.ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
                    a.frame(png); b.recycle(); progress((i + 1f) / s.frames)
                }
            }
            Format.Moho, Format.MohoRig, Format.MohoBones, Format.MohoLua, Format.Adobe, Format.Blender, Format.Gltf -> {
                val target = when (f) { Format.Moho -> "moho"; Format.MohoRig -> "moho_rig"; Format.MohoBones -> "moho_bones"; Format.MohoLua -> "moho_lua"; Format.Adobe -> "adobe"; Format.Gltf -> "gltf"; else -> "blender" }
                // التقدّم يجي من المحرك أثناء التصدير
                val poll = Thread { try { while (!Thread.currentThread().isInterrupted) { progress(com.risha.studio.engine.Native.nExportProgress() * 0.98f); Thread.sleep(150) } } catch (_: InterruptedException) {} }
                poll.start()
                val res = try { org.json.JSONObject(p.exportForeign(target, file.absolutePath)) } finally { poll.interrupt() }
                if (res.has("error")) throw IllegalStateException(res.getString("error"))
                val notes = res.optJSONArray("notes")
                lastNote = (0 until (notes?.length() ?: 0)).joinToString("\n") { "• " + notes!!.getString(it) }
            }
        }
        progress(1f)
        return file to publish(ctx, file, f)
    }

    /** ينسخ الملف إلى المعرض (صور/فيديو) أو التنزيلات عبر MediaStore. */
    internal fun publish(ctx: Context, file: File, f: Format): Uri? {
        if (Build.VERSION.SDK_INT < 29) return null
        val (coll, dir) = when (f) {
            Format.Png, Format.Gif, Format.Apng, Format.Sprite, Format.Sticker -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_PICTURES
            Format.Mp4, Format.Timelapse, Format.StickerVideo, Format.WebmClear -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_MOVIES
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
