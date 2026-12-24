package com.risha.studio.home

import android.content.Context
import android.net.Uri
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import java.io.File

/** فتح ملفات من الموبايل: أي صيغة، أرشيف ZIP أو RAR، ومقسوم لأجزاء إذا انحددت أجزاؤه سوية. */
object ImportFiles {
    fun open(ctx: Context, store: ProjectStore, uris: List<Uri>): Pair<Project, String> {
        val dir = File(ctx.cacheDir, "incoming").apply { deleteRecursively(); mkdirs() }
        try {
            val files = uris.mapIndexed { i, u ->
                val f = File(dir, "$i.bin")
                (ctx.contentResolver.openInputStream(u) ?: error("ما كدرت أقرا الملف")).use { a -> f.outputStream().use { a.copyTo(it, 1 shl 16) } }
                (displayName(ctx, u) ?: u.lastPathSegment?.substringAfterLast('/') ?: "مستورد") to f
            }
            return open(store, files, dir)
        } finally { dir.deleteRecursively() }
    }

    fun open(store: ProjectStore, files: List<Pair<String, File>>, tmp: File): Pair<Project, String> {
        var first: Pair<Project, String>? = null
        var count = 0
        val notes = mutableListOf<String>()
        fun add(r: Pair<Project, String>) { count++; if (first == null) first = r else r.first.close(); if (r.second.isNotBlank()) notes += r.second }
        fun base(n: String) = n.substringBeforeLast('.').ifBlank { "مستورد" }
        val (own, other) = files.partition { isRisha(it.second) }
        own.forEach { add(store.import(it.second.readBytes(), base(it.first))) }
        if (other.isNotEmpty()) runCatching {
            val all = Native.importPaths(other, tmp)
            // اسم الأرشيف المقسوم من آخر جزء (‎.zip‎)، وإلا من أول ملف
            val b = base((other.firstOrNull { it.first.lowercase().endsWith(".zip") } ?: other[0]).first)
            all.forEachIndexed { i, (t, d) -> add(store.import(d, t.substringBeforeLast('.').ifBlank { if (all.size == 1) b else "$b ${i + 1}" })) }
        }.onFailure { if (first == null) throw it else notes += it.message ?: "" }
        val f = first ?: error("ما انحدد ولا ملف")
        val warn = notes.distinct().joinToString("\n")
        return f.first to if (count > 1) "انفتح $count مشاريع وتلگاها بقائمة المشاريع. $warn".trim() else warn
    }

    /** مشروع ريشة = zip بيه document/document.json. نقرا فهرسه بس. */
    private fun isRisha(f: File): Boolean = runCatching { java.util.zip.ZipFile(f).use { it.getEntry("document/document.json") != null } }.getOrDefault(false)
}
