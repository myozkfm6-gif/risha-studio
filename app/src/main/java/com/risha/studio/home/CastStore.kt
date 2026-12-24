package com.risha.studio.home

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.export.Sticker
import java.io.File

/** «شخصياتي»: كل شخصية ملف .risha لوحدها (بعظامها وحركتها وفيزياءها) تنضاف لأي مشهد. */
class CastStore(ctx: Context) {
    class Member(val file: File, val thumb: File) { val name: String get() = file.nameWithoutExtension }

    private val dir = File(ctx.filesDir, "characters").apply { mkdirs() }

    fun list(): List<Member> = dir.listFiles { f -> f.extension == "risha" }.orEmpty().sortedByDescending { it.lastModified() }.map { Member(it, thumbOf(it)) }
    private fun thumbOf(f: File) = File(dir, f.nameWithoutExtension + ".png")
    fun thumb(m: Member): Bitmap? = if (m.thumb.isFile) BitmapFactory.decodeFile(m.thumb.path) else null

    private fun free(name: String): File {
        val clean = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").trim().ifEmpty { "شخصية" }.take(50)
        var f = File(dir, "$clean.risha"); var i = 2
        while (f.exists()) f = File(dir, "$clean (${i++}).risha")
        return f
    }

    /** ياخذ شخصية من المشهد المفتوح. المشروع نفسه ما يتغير. */
    fun save(from: Project, who: String?, name: String, frame: Float): Member {
        val f = free(name)
        val (q, _) = Project.openBytes(from.saveBytes(), null)
        try {
            q.call("keep_character", obj("name" to f.nameWithoutExtension).apply { if (who != null) put("who", who) })
            // نكتب ملف مؤقت أول: انقطاع بالنص ما يخرب المخزن
            val tmp = File(dir, f.name + ".tmp"); tmp.writeBytes(q.saveBytes())
            check(tmp.renameTo(f)) { "ما گدرت أكتب الملف" }
            runCatching { val b = Sticker.frames(q, listOf(frame), false, null)[0]; thumbOf(f).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) }; b.recycle() }
        } finally { q.close() }
        return Member(f, thumbOf(f))
    }

    fun rename(m: Member, name: String): Boolean { val to = free(name); return m.file.renameTo(to) && (!m.thumb.isFile || m.thumb.renameTo(thumbOf(to))) }
    fun delete(m: Member) { m.file.delete(); m.thumb.delete() }
}
