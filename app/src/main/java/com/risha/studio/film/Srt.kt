package com.risha.studio.film

import android.content.Context
import com.risha.studio.engine.Project
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

/** ترجمة SRT: قراءة وكتابة عناوين الفيلم. */
object Srt {
    data class Line(val from: Double, val to: Double, val text: String)

    private val TIME = Regex("""(\d+):(\d+):(\d+)[,.](\d+)\s*-->\s*(\d+):(\d+):(\d+)[,.](\d+)""")

    fun parse(text: String): List<Line> = text.removePrefix("\uFEFF").replace("\r", "").split(Regex("\n\\s*\n")).mapNotNull { block ->
        val lines = block.trim('\n').split('\n')
        val at = lines.indexOfFirst { TIME.containsMatchIn(it) }
        if (at < 0) return@mapNotNull null
        val g = TIME.find(lines[at])!!.groupValues
        fun t(i: Int) = g[i].toInt() * 3600.0 + g[i + 1].toInt() * 60 + g[i + 2].toInt() + g[i + 3].padEnd(3, '0').take(3).toInt() / 1000.0
        val words = lines.drop(at + 1).joinToString("\n").replace(Regex("<[^>]+>"), "").trim()
        if (words.isEmpty() || t(5) <= t(1)) null else Line(t(1), t(5), words)
    }.sortedBy { it.from }

    private fun stamp(s: Double): String {
        val ms = (s * 1000).roundToInt()
        return "%02d:%02d:%02d,%03d".format(java.util.Locale.US, ms / 3600000, ms / 60000 % 60, ms / 1000 % 60, ms % 1000)
    }

    fun write(lines: List<Line>): String = lines.sortedBy { it.from }.mapIndexed { i, l -> "${i + 1}\n${stamp(l.from)} --> ${stamp(l.to)}\n${l.text}\n" }.joinToString("\n")

    fun of(f: Film): List<Line> = f.tracks.filter { !it.off }.flatMap { it.clips }.filter { it.kind == "title" && it.text.isNotBlank() }
        .map { Line(it.start.toDouble() / f.fps, it.end.toDouble() / f.fps, it.text) }

    /** يضيف مسار عناوين جديد بأسطر الترجمة. */
    fun addTo(f: Film, lines: List<Line>): Film {
        require(lines.isNotEmpty()) { "ملف الترجمة فارغ أو غير صالح" }
        var id = f.tracks.maxOfOrNull { t -> maxOf(t.id, t.clips.maxOfOrNull { it.id } ?: 0) } ?: 0
        val track = ++id
        var end = 0
        val clips = lines.mapNotNull { l ->
            val a = maxOf((l.from * f.fps).roundToInt(), end); val b = (l.to * f.fps).roundToInt()
            if (b <= a) null else Clip(++id, "title", l.text.take(24), start = a, len = b - a, text = l.text, y = Chan(0.4f),
                style = TitleStyle("plex", 0.05f, box = 0x99000000.toInt(), anim = "none", shadow = false)).also { end = b }
        }
        val at = f.tracks.indexOfLast { !it.audio } + 1
        return f.copy(tracks = f.tracks.toMutableList().also { it.add(at, Track(track, false, clips)) })
    }
}

/** أنيماتيك من لوحة القصة: كل لقطة صورة ثابتة من المشروع بمدتها، والحركة والحوار عناوين. */
object Animatic {
    fun film(name: String, scene: String, w: Int, h: Int, fps: Int, frames: Int, panels: List<JSONObject>): Film {
        var id = 10L; var at = 0
        val v = ArrayList<Clip>(); val t = ArrayList<Clip>()
        panels.forEachIndexed { i, p ->
            val len = maxOf(1, (p.optDouble("seconds", 2.0) * fps).roundToInt())
            v += Clip(id++, "scene", "لقطة ${i + 1}", scene, at, len, inSec = p.optInt("frame") / fps.toFloat(), srcSec = frames / fps.toFloat(), speed = 0f)
            val words = listOf(p.optString("action"), p.optString("dialog")).filter { it.isNotBlank() }.joinToString("\n")
            if (words.isNotEmpty()) t += Clip(id++, "title", words.take(24), start = at, len = len, text = words, y = Chan(0.38f), style = TitleStyle("plex", 0.045f, box = 0x88000000.toInt(), anim = "none", shadow = false))
            at += len
        }
        return Film(name, w, h, fps, listOf(Track(1, false, v), Track(2, false, t), Track(3, true)))
    }

    fun create(ctx: Context, p: Project, panels: List<JSONObject>): File {
        val s = p.summary
        // نسخة من المشهد وية الفيلم حتى ما يتغير إذا المشروع تعدّل بعدين
        val scene = File(Films.media(ctx), "animatic_${System.currentTimeMillis()}.risha").apply { writeBytes(p.saveBytes()) }
        val fps = s.fps.coerceAtLeast(1)
        return Films.create(ctx, film("أنيماتيك ${s.name}", scene.absolutePath, s.width, s.height, fps, s.frames, panels))
    }
}
