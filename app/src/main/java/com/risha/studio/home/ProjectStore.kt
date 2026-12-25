package com.risha.studio.home

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import java.io.File

data class ProjectEntry(val file: File, val name: String, val modified: Long, val thumb: File, val number: Int = 0)

/** مشاريع المستخدم داخل ذاكرة التطبيق: ملف .risha + صورة مصغّرة لكل مشروع. */
class ProjectStore(ctx: Context) {
    val dir = File(ctx.filesDir, "projects").apply { mkdirs() }
    private val thumbs = File(ctx.filesDir, "thumbs").apply { mkdirs() }

    private val numbersFile = File(ctx.filesDir, "project_numbers.json")

    /** رقم ثابت لكل مشروع (ينضاف تلقائياً ولا يتغير بإعادة التسمية). */
    @Synchronized private fun numbers(files: List<File>): Map<String, Int> {
        val o = runCatching { org.json.JSONObject(numbersFile.readText()) }.getOrElse { org.json.JSONObject() }
        var next = o.optInt("_next", 1)
        var changed = false
        // المشاريع القديمة بدون رقم: حسب تاريخها، الأقدم أولاً
        files.sortedBy { it.lastModified() }.forEach { f ->
            if (!o.has(f.name)) { o.put(f.name, next++); changed = true }
        }
        if (changed) { o.put("_next", next); numbersFile.writeText(o.toString()) }
        return o.keys().asSequence().filter { it != "_next" }.associateWith { o.getInt(it) }
    }

    @Synchronized private fun moveNumber(from: File, to: File) {
        val o = runCatching { org.json.JSONObject(numbersFile.readText()) }.getOrElse { return }
        if (o.has(from.name)) { o.put(to.name, o.getInt(from.name)); o.remove(from.name); numbersFile.writeText(o.toString()) }
    }

    fun list(): List<ProjectEntry> {
        val files = dir.listFiles { f -> f.extension == "risha" }.orEmpty().toList()
        val nums = numbers(files)
        return files.map { ProjectEntry(it, it.nameWithoutExtension, it.lastModified(), File(thumbs, it.nameWithoutExtension + ".png"), nums[it.name] ?: 0) }
            .sortedByDescending { it.modified }
    }

    fun numberOf(f: File?): Int = f?.let { ff -> list().firstOrNull { it.file == ff }?.number } ?: 0
    fun byNumber(n: Int): ProjectEntry? = list().firstOrNull { it.number == n }

    fun uniqueFile(base: String): File {
        val clean = base.replace(Regex("[\\\\/:*?\"<>|]"), "_").trim().ifEmpty { "مشروع" }.take(60)
        var f = File(dir, "$clean.risha")
        var i = 2
        while (f.exists()) { f = File(dir, "$clean ($i).risha"); i++ }
        return f
    }

    fun create(name: String, w: Int, h: Int, fps: Int, frames: Int): Project {
        val f = uniqueFile(name)
        val p = Project.create(f.nameWithoutExtension, w, h, fps, frames, f)
        p.save()
        writeThumb(p)
        return p
    }

    /** مشروع مفتوح بالذاكرة (بدون ملف) ياخذ ملفه بالمخزن. */
    fun adopt(p: Project, name: String): Project { p.file = uniqueFile(name); p.save(); writeThumb(p); return p }

    fun writeThumb(p: Project) {
        val f = p.file ?: return
        runCatching {
            val s = p.summary
            val scale = (360f / maxOf(s.width, s.height)).coerceAtMost(1f)
            val b = Renderer().renderFrame(p, 0f, scale)
            File(thumbs, f.nameWithoutExtension + ".png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) }
            b.recycle()
        }
    }

    fun thumb(e: ProjectEntry): Bitmap? = if (e.thumb.isFile) BitmapFactory.decodeFile(e.thumb.absolutePath) else null

    fun rename(e: ProjectEntry, name: String): Boolean {
        val to = uniqueFile(name)
        val ok = e.file.renameTo(to)
        if (ok) moveNumber(e.file, to)
        if (ok) e.thumb.renameTo(File(thumbs, to.nameWithoutExtension + ".png"))
        return ok
    }

    fun duplicate(e: ProjectEntry): File {
        val to = uniqueFile(e.name + " نسخة")
        e.file.copyTo(to)
        if (e.thumb.isFile) e.thumb.copyTo(File(thumbs, to.nameWithoutExtension + ".png"), overwrite = true)
        return to
    }

    /** يرجّع نسخة سابقة كمشروع جديد (الأصلي يبقى مثل ما هو). */
    fun restoreVersion(e: ProjectEntry, v: File): File {
        val t = java.text.SimpleDateFormat("MM/dd HH:mm", java.util.Locale.US).format(java.util.Date(com.risha.studio.engine.Versions.timeOf(v)))
        val to = uniqueFile(e.name + " (" + t.replace('/', '-') + ")")
        v.copyTo(to)
        return to
    }

    fun delete(e: ProjectEntry) {
        com.risha.studio.engine.Versions.dir(e.file).deleteRecursively()
        e.file.delete(); e.thumb.delete()
        File(e.file.path + ".bak").delete()
    }

    /** يستورد ملف .risha (من مشاركة أو من الأمثلة) كمشروع جديد بعد التحقق من صلاحيته. */
    fun import(bytes: ByteArray, name: String): Pair<Project, String> {
        val f = uniqueFile(name)
        val (p, warn) = Project.openBytes(bytes, f)
        p.save()
        writeThumb(p)
        return p to warn
    }
}
