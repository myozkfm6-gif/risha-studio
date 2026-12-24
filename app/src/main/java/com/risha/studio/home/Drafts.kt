package com.risha.studio.home

import com.risha.studio.engine.Project
import java.io.File

/**
 * الشغل ما يضيع: كل شوية تنكتب مسودة جنب المشروع بخيط ثاني، وتنمسح أول ما ينحفظ أو ينسد عادي.
 * إذا بقت مسودة، معناها التطبيق انطفى فجأة (بطارية، ذاكرة، خطأ)، والشاشة الرئيسية تعرض ترجعها.
 */
object Drafts {
    const val EVERY = 45_000L
    fun of(f: File) = File(File(f.parentFile, ".drafts").apply { mkdirs() }, f.name + ".draft")
    fun clear(f: File?) { f?.let { of(it).delete() } }
    /** المسودات الباقية: (ملف المشروع، المسودة)، والمسودة أحدث من الملف. */
    fun left(dir: File): List<Pair<File, File>> = File(dir, ".drafts").listFiles { x -> x.name.endsWith(".draft") }.orEmpty()
        .map { File(dir, it.name.removeSuffix(".draft")) to it }.filter { (f, d) -> (d.length() > 0 && d.lastModified() >= f.lastModified()).also { ok -> if (!ok) d.delete() } }

    /** يرجع المسودة مكان المشروع. الملف القديم يبقى بـ«النسخ السابقة». */
    fun restore(f: File, d: File): Project {
        val (p, _) = Project.open(d)
        if (f.isFile) File(com.risha.studio.engine.Versions.dir(f).apply { mkdirs() }, "%013d.risha".format(System.currentTimeMillis())).let { f.copyTo(it, true) }
        p.save(f); d.delete()
        return p
    }
}
