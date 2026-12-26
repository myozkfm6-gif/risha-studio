package com.risha.studio.film

import android.content.Context
import com.risha.studio.home.Montage
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** مفتاح حركة: الإطار محسوب من بداية المقطع. ease: linear أو smooth أو hold أو back أو bounce. */
data class FKey(val f: Int, val v: Float, val ease: String = "smooth")

/** قناة تتحرك: قيمة ثابتة، وإذا بيها مفاتيح تنحسب منها. */
data class Chan(val base: Float, val keys: List<FKey> = emptyList()) {
    fun at(f: Float): Float {
        if (keys.isEmpty()) return base
        if (f <= keys.first().f) return keys.first().v
        val i = keys.indexOfLast { it.f <= f }; val a = keys[i]; val b = keys.getOrNull(i + 1) ?: return a.v
        return a.v + (b.v - a.v) * ease(a.ease, (f - a.f) / (b.f - a.f))
    }
    /** يغير القيمة: إذا القناة متحركة ينحط مفتاح بالإطار، وإلا تتغير القيمة الثابتة. */
    fun set(f: Int, v: Float, key: Boolean = keys.isNotEmpty(), ease: String = "smooth") = if (!key) copy(base = v) else
        copy(base = v, keys = (keys.filter { it.f != f } + FKey(f, v, keys.firstOrNull { it.f == f }?.ease ?: ease)).sortedBy { it.f })
    fun drop(f: Int) = copy(keys = keys.filter { it.f != f }).let { if (it.keys.isEmpty()) it.copy(base = at(f.toFloat())) else it }
    fun shift(d: Int) = copy(keys = keys.map { it.copy(f = it.f + d) })
    companion object {
        fun ease(k: String, t: Float): Float = when (k) {
            "linear" -> t; "hold" -> 0f
            "back" -> { val u = t - 1; 1 + 2.7f * u * u * u + 1.7f * u * u }
            "bounce" -> { val n = 7.5625f; val d = 2.75f; when { t < 1 / d -> n * t * t; t < 2 / d -> n * (t - 1.5f / d).let { it * it } + 0.75f; t < 2.5f / d -> n * (t - 2.25f / d).let { it * it } + 0.9375f; else -> n * (t - 2.625f / d).let { it * it } + 0.984375f } }
            else -> t * t * (3 - 2 * t)
        }
    }
}

/** تصحيح الألوان: كل القيم من ‎-1 لـ1 وصفر = بدون تغيير. */
data class Grade(val light: Float = 0f, val contrast: Float = 0f, val sat: Float = 0f, val warm: Float = 0f, val tint: Float = 0f, val hue: Float = 0f, val fade: Float = 0f, val vignette: Float = 0f) {
    val plain get() = this == Grade()
}

data class TitleStyle(val font: String = "lalezar", val size: Float = 0.11f, val color: Int = -1, val stroke: Int = 0, val strokeW: Float = 0f, val box: Int = 0, val shadow: Boolean = true, val anim: String = "pop", val align: Int = 1)

/**
 * مقطع على مسار. الوقت بإطارات الفيلم، و[inSec] مكان البداية بالمصدر بالثواني.
 * kind: scene مشروع ريشة، video، image، title، color، audio.
 */
data class Clip(
    val id: Long, val kind: String, val name: String = "", val path: String = "", val start: Int = 0, val len: Int = 48,
    val inSec: Float = 0f, val srcSec: Float = 0f, val speed: Float = 1f, val reverse: Boolean = false, val loop: Boolean = false,
    val x: Chan = Chan(0f), val y: Chan = Chan(0f), val scale: Chan = Chan(1f), val rot: Chan = Chan(0f), val alpha: Chan = Chan(1f), val volume: Chan = Chan(1f),
    val fadeIn: Int = 0, val fadeOut: Int = 0, val duck: Boolean = false,
    val trans: String = "cut", val transLen: Int = 12, val blend: String = "normal", val mask: String = "none", val flip: Boolean = false, val fill: Boolean = false,
    val grade: Grade = Grade(), val keyColor: Int = 0, val keyTol: Float = 0.25f,
    /** مشهد بدون خلفية: ينرسم فوق الي تحته، والطبقات بـ[hide] ما تبين. */
    val clear: Boolean = false, val hide: List<Long> = emptyList(),
    val color: Int = 0xFF1B2430.toInt(), val text: String = "", val style: TitleStyle = TitleStyle(),
) {
    val end get() = start + len
    val visual get() = kind != "audio"
    val sound get() = kind == "audio" || kind == "scene" || kind == "video"
    val timed get() = kind == "scene" || kind == "video" || kind == "audio"
    /** ثانية المصدر عند إطار من الفيلم. يكمل بعد نهاية المقطع حتى الانتقالات تلگى صورة. */
    fun source(f: Float, fps: Int): Float {
        val u = (f - start) / fps * speed
        var s = if (reverse) inSec + len.toFloat() / fps * speed - u else inSec + u
        if (loop && srcSec > 0f) { s %= srcSec; if (s < 0) s += srcSec }
        return s.coerceIn(0f, max(0f, srcSec))
    }
    /** أطول طول ممكن من مكان البداية الحالي (-1 = مفتوح). */
    fun maxLen(fps: Int) = if (!timed || loop || srcSec <= 0f || speed <= 0f) Int.MAX_VALUE else max(1, ((srcSec - inSec) / speed * fps + 0.5f).toInt())
    fun chan(k: String) = when (k) { "x" -> x; "y" -> y; "scale" -> scale; "rot" -> rot; "alpha" -> alpha; else -> volume }
    fun with(k: String, c: Chan) = when (k) { "x" -> copy(x = c); "y" -> copy(y = c); "scale" -> copy(scale = c); "rot" -> copy(rot = c); "alpha" -> copy(alpha = c); else -> copy(volume = c) }
    val moving get() = CHANS.any { chan(it).keys.isNotEmpty() }
    fun keyFrames() = CHANS.flatMap { k -> chan(k).keys.map { it.f } }.distinct().sorted()
    companion object { val CHANS = listOf("x", "y", "scale", "rot", "alpha", "volume") }
}

data class Track(val id: Long, val audio: Boolean, val clips: List<Clip> = emptyList(), val off: Boolean = false, val lock: Boolean = false) {
    fun at(f: Int) = clips.firstOrNull { f >= it.start && f < it.end }
}

/** فيلم: المسارات من الأسفل للأعلى، والصوت بمساراته. كل التعديلات ترجع نسخة جديدة، فالتراجع مضمون. */
data class Film(val name: String, val w: Int = 1920, val h: Int = 1080, val fps: Int = 24, val tracks: List<Track> = listOf(Track(1, false), Track(2, false), Track(3, true)), val back: Int = 0xFF000000.toInt()) {
    val len get() = tracks.maxOfOrNull { t -> t.clips.maxOfOrNull { it.end } ?: 0 } ?: 0
    val clips get() = tracks.flatMap { it.clips }
    fun clip(id: Long) = clips.firstOrNull { it.id == id }
    fun trackOf(id: Long) = tracks.firstOrNull { t -> t.clips.any { it.id == id } }
    private fun fresh() = (tracks.maxOfOrNull { t -> max(t.id, t.clips.maxOfOrNull { it.id } ?: 0) } ?: 0) + 1
    private fun swap(t: Track) = copy(tracks = tracks.map { if (it.id == t.id) t else it })
    fun edit(id: Long, f: (Clip) -> Clip) = copy(tracks = tracks.map { t -> if (t.clips.none { it.id == id }) t else t.copy(clips = t.clips.map { if (it.id == id) f(it) else it }.sortedBy { it.start }) })
    fun track(id: Long, f: (Track) -> Track) = copy(tracks = tracks.map { if (it.id == id) f(it) else it })
    fun addTrack(audio: Boolean): Film { val t = Track(fresh(), audio); return if (audio) copy(tracks = tracks + t) else copy(tracks = tracks.toMutableList().also { l -> l.add(l.indexOfLast { !it.audio } + 1, t) }) }
    fun dropEmpty() = copy(tracks = tracks.filterIndexed { i, t -> t.clips.isNotEmpty() || i < 1 })

    /** أقرب مكان فارغ يكفي [len] بالمسار. */
    fun freeAt(t: Track, start: Int, len: Int, skip: Long = -1): Int {
        val o = t.clips.filter { it.id != skip }.sortedBy { it.start }; val want = max(0, start); val spots = ArrayList<IntRange>(); var p = 0
        for (c in o) { if (c.start - p >= len) spots += p..(c.start - len); p = max(p, c.end) }
        spots += p..Int.MAX_VALUE / 2
        return spots.map { want.coerceIn(it.first, it.last) }.minBy { abs(it - want) }
    }
    /** يضيف مقطع: على المسار المطلوب إذا بيه مكان بنفس الوقت، وإلا على مسار فارغ أو جديد. */
    fun add(c: Clip, at: Int, above: Boolean = false): Pair<Film, Long> {
        val audio = !c.visual; var f = this
        val fits = { t: Track -> t.audio == audio && !t.lock && t.clips.none { it.start < at + c.len && it.end > at } }
        val cand = f.tracks.filter(fits); var t = if (above) cand.lastOrNull { x -> f.tracks.indexOf(x) > (f.tracks.indexOfLast { y -> !y.audio && y.clips.any { it.start < at + c.len && it.end > at } }) } else cand.firstOrNull()
        if (t == null) { f = f.addTrack(audio); t = f.tracks.filter { it.audio == audio }.last() }
        val id = f.fresh(); return f.swap(t.copy(clips = (t.clips + c.copy(id = id, start = at)).sortedBy { it.start })) to id
    }
    /** خلفية: وره كل الصور بنفس الوقت. إذا المسار السفلي مشغول ينفتح مسار جوّاه. */
    fun addUnder(c: Clip, at: Int): Pair<Film, Long> {
        val low = tracks.indexOfFirst { !it.audio && it.clips.any { k -> k.start < at + c.len && k.end > at } }
        if (low < 0) return add(c, at)
        val t = tracks.take(low).firstOrNull { !it.audio && !it.lock } ?: return Track(fresh(), false).let { n -> copy(tracks = listOf(n) + tracks).addUnder(c, at) }
        val id = fresh(); return swap(t.copy(clips = (t.clips + c.copy(id = id, start = at)).sortedBy { it.start })) to id
    }
    fun remove(id: Long, ripple: Boolean = false): Film { val t = trackOf(id) ?: return this; val c = clip(id)!!
        return swap(t.copy(clips = t.clips.filter { it.id != id }.map { if (ripple && it.start >= c.end) it.copy(start = it.start - c.len) else it })) }
    fun duplicate(id: Long): Pair<Film, Long> { val t = trackOf(id)!!; val c = clip(id)!!; val n = fresh(); return swap(t.copy(clips = (t.clips + c.copy(id = n, start = freeAt(t, c.end, c.len), trans = "cut")).sortedBy { it.start })) to n }

    /** قص المقطع عند إطار: الحركة والصوت يكملون بالنصف الثاني من نفس المكان. */
    fun split(id: Long, f: Int): Pair<Film, Long>? {
        val c = clip(id) ?: return null; val d = f - c.start; if (d <= 0 || d >= c.len) return null
        val n = fresh(); var a = c.copy(len = d, fadeOut = 0); var b = c.copy(id = n, start = f, len = c.len - d, trans = "cut", fadeIn = 0)
        val s = d.toFloat() / fps * c.speed
        if (c.reverse) a = a.copy(inSec = c.inSec + (c.len - d).toFloat() / fps * c.speed) else b = b.copy(inSec = c.inSec + s)
        for (k in Clip.CHANS) { val ch = c.chan(k); if (ch.keys.isEmpty()) continue
            val v = ch.at(d.toFloat()); val e = ch.keys.lastOrNull { it.f <= d }?.ease ?: "smooth"
            a = a.with(k, ch.copy(keys = ch.keys.filter { it.f < d } + FKey(d, v))); b = b.with(k, ch.copy(keys = (listOf(FKey(0, v, e)) + ch.keys.filter { it.f > d }.map { it.copy(f = it.f - d) }))) }
        val t = trackOf(id)!!; return swap(t.copy(clips = (t.clips.filter { it.id != id } + a + b).sortedBy { it.start })) to n
    }
    /** سحب حافة: left يغير البداية ويدخل بالمصدر، وما يتعدى الجيران ولا نهاية المصدر. */
    fun trim(id: Long, left: Boolean, to: Int): Film {
        val t = trackOf(id) ?: return this; val c = clip(id)!!; val o = t.clips.filter { it.id != id }
        if (!left) { val cap = o.filter { it.start >= c.end }.minOfOrNull { it.start } ?: Int.MAX_VALUE; val n = (min(to, cap) - c.start).coerceIn(1, c.maxLen(fps))
            // المعكوس: نهاية المقطع هي بداية المصدر، فأول لقطة تبقى مكانها
            return edit(id) { if (c.reverse && c.timed) { val d = (n - c.len).toFloat() / fps * c.speed; val i = c.inSec - d; if (i < 0f) it else it.copy(len = n, inSec = i) } else it.copy(len = n) } }
        val cap = o.filter { it.end <= c.start }.maxOfOrNull { it.end } ?: 0; var s = to.coerceIn(cap, c.end - 1)
        if (c.timed && !c.loop && !c.reverse && c.speed > 0f) s = max(s, c.start - (c.inSec / c.speed * fps).toInt())
        val d = s - c.start
        return edit(id) { var r = it.copy(start = s, len = c.len - d); if (c.timed && !c.reverse) r = r.copy(inSec = max(0f, c.inSec + d.toFloat() / fps * c.speed)); for (k in Clip.CHANS) r = r.with(k, r.chan(k).shift(-d)); r }
    }
    /** ينقل لوقت ومسار، ويلزگ على حواف المقاطع والمؤشر، وما يركب على غيره أبداً. */
    fun move(id: Long, start: Int, trackId: Long, snap: Int, head: Int): Film {
        val c = clip(id) ?: return this; val from = trackOf(id)!!; val to = tracks.firstOrNull { it.id == trackId && it.audio == from.audio && !it.lock } ?: from
        val edges = clips.filter { it.id != id }.flatMap { listOf(it.start, it.end) } + head + 0
        var s = max(0, start); edges.flatMap { listOf(it, it - c.len) }.filter { it >= 0 }.minByOrNull { abs(it - s) }?.let { if (abs(it - s) <= snap) s = it }
        s = freeAt(to, s, c.len, id)
        val base = copy(tracks = tracks.map { t -> if (t.id == from.id) t.copy(clips = t.clips.filter { it.id != id }) else t })
        return base.track(to.id) { it.copy(clips = (it.clips + c.copy(start = s)).sortedBy { x -> x.start }) }
    }
    /** السرعة تغير الطول حتى يبقى نفس الجزء من المصدر، ومفاتيح الحركة تنكمش وياه. */
    fun speed(id: Long, v: Float): Film {
        val c = clip(id) ?: return this; val t = trackOf(id)!!; if (!c.timed) return this; val s = v.coerceIn(0.1f, 8f)
        val room = (t.clips.filter { it.start >= c.end }.minOfOrNull { it.start } ?: Int.MAX_VALUE) - c.start
        val n = (c.len * (c.speed.takeIf { it > 0f } ?: s) / s).roundToInt().coerceIn(1, max(1, room)); val k = n / c.len.toFloat()
        return edit(id) { var r = it.copy(speed = s, len = n); for (q in Clip.CHANS) r = r.with(q, r.chan(q).let { ch -> ch.copy(keys = ch.keys.map { x -> x.copy(f = (x.f * k).roundToInt()) }.distinctBy { x -> x.f }) }); r }
    }
    /** تجميد الصورة عند إطار: ينقص المقطع وتنحط لقطة واقفة بالنص. */
    fun freeze(id: Long, f: Int, hold: Int): Pair<Film, Long>? {
        val c0 = clip(id) ?: return null; val sec = c0.source(f.toFloat(), fps); val (a, right) = split(id, f) ?: return null
        val t = a.trackOf(right)!!; val n = a.fresh(); val r = a.clip(right)!!
        val still = r.copy(id = n, start = f, len = hold, inSec = sec, speed = 0f, reverse = false, volume = Chan(0f), x = Chan(r.x.at(0f)), y = Chan(r.y.at(0f)), scale = Chan(r.scale.at(0f)), rot = Chan(r.rot.at(0f)), alpha = Chan(r.alpha.at(0f)))
        return a.swap(t.copy(clips = (t.clips.map { if (it.start >= f) it.copy(start = it.start + hold) else it } + still).sortedBy { it.start })) to n
    }
    /** المقطع الي ينتهي وين ما يبدي هذا (للانتقال). */
    fun before(c: Clip) = trackOf(c.id)?.clips?.firstOrNull { it.id != c.id && abs(it.end - c.start) <= 1 && it.end <= c.start }

    fun toJson(): JSONObject = JSONObject().put("v", 1).put("name", name).put("w", w).put("h", h).put("fps", fps).put("back", back).put("tracks", JSONArray(tracks.map { t ->
        JSONObject().put("id", t.id).put("audio", t.audio).put("off", t.off).put("lock", t.lock).put("clips", JSONArray(t.clips.map { FilmJson.clip(it) })) }))
    companion object {
        fun fromJson(o: JSONObject) = Film(o.optString("name", "فيلمي"), o.optInt("w", 1920), o.optInt("h", 1080), o.optInt("fps", 24),
            o.getJSONArray("tracks").let { a -> (0 until a.length()).map { a.getJSONObject(it) }.map { t -> Track(t.getLong("id"), t.optBoolean("audio"), t.getJSONArray("clips").let { c -> (0 until c.length()).map { FilmJson.clip(c.getJSONObject(it)) } }, t.optBoolean("off"), t.optBoolean("lock")) } }, o.optInt("back", 0xFF000000.toInt()))

        /** مونتاج النسخ القديمة يصير فيلم: المشاهد مسار، والنصوص مسار فوقها، والموسيقى مسار صوت. */
        fun from(m: Montage): Film {
            var id = 10L; var at = 0; val v = ArrayList<Clip>(); val txt = ArrayList<Clip>()
            for (i in m.items) {
                val n = i.outFrames(m.fps); val tr = i.transition
                v += if (i.kind == "card") Clip(id++, "color", i.title, start = at, len = n, color = i.bg, trans = tr, transLen = i.transFrames)
                else Clip(id++, "scene", i.title, i.path, at, n, inSec = i.from / i.fps.coerceAtLeast(1).toFloat(), srcSec = i.frames / i.fps.coerceAtLeast(1).toFloat(), trans = tr, transLen = i.transFrames)
                if (i.kind == "card" && i.title.isNotBlank()) txt += Clip(id++, "title", i.title, start = at, len = n, text = i.title, style = TitleStyle("plex", 0.09f, shadow = false, anim = "fade"))
                if (i.caption.isNotBlank()) txt += Clip(id++, "title", i.caption, start = at, len = n, y = Chan(0.41f), text = i.caption, style = TitleStyle("plex", 0.046f, box = 0x6E000000, anim = "none"))
                at += n
            }
            val mus = m.music?.let { listOf(Clip(id++, "audio", "موسيقى", it, 0, max(1, at), volume = Chan(m.musicVolume), loop = true, fadeOut = min(at, m.fps * 2))) } ?: emptyList()
            return Film(m.name, m.width, m.height, m.fps, listOf(Track(1, false, v), Track(2, false, txt), Track(3, true, mus)))
        }
    }
}

private object FilmJson {
    private fun chan(c: Chan): Any = if (c.keys.isEmpty()) c.base.toDouble() else JSONObject().put("b", c.base.toDouble()).put("k", JSONArray(c.keys.map { JSONArray(listOf(it.f, it.v.toDouble(), it.ease)) }))
    private fun chan(o: JSONObject, k: String, d: Float): Chan = when (val v = o.opt(k)) { null -> Chan(d); is Number -> Chan(v.toFloat())
        is JSONObject -> Chan(v.getDouble("b").toFloat(), v.getJSONArray("k").let { a -> (0 until a.length()).map { a.getJSONArray(it).let { q -> FKey(q.getInt(0), q.getDouble(1).toFloat(), q.optString(2, "smooth")) } } }); else -> Chan(d) }
    fun clip(c: Clip): JSONObject = JSONObject().put("id", c.id).put("kind", c.kind).put("name", c.name).put("path", c.path).put("start", c.start).put("len", c.len).put("in", c.inSec.toDouble()).put("src", c.srcSec.toDouble())
        .put("speed", c.speed.toDouble()).put("rev", c.reverse).put("loop", c.loop).also { o -> Clip.CHANS.forEach { o.put(it, chan(c.chan(it))) } }.put("fin", c.fadeIn).put("fout", c.fadeOut).put("duck", c.duck)
        .put("trans", c.trans).put("tlen", c.transLen).put("blend", c.blend).put("mask", c.mask).put("flip", c.flip).put("fill", c.fill)
        .put("grade", c.grade.let { JSONArray(listOf(it.light, it.contrast, it.sat, it.warm, it.tint, it.hue, it.fade, it.vignette).map { v -> v.toDouble() }) }).put("kc", c.keyColor).put("kt", c.keyTol.toDouble())
        .put("clear", c.clear).put("hide", JSONArray(c.hide)).put("color", c.color).put("text", c.text)
        .put("style", c.style.let { JSONObject().put("font", it.font).put("size", it.size.toDouble()).put("color", it.color).put("stroke", it.stroke).put("sw", it.strokeW.toDouble()).put("box", it.box).put("shadow", it.shadow).put("anim", it.anim).put("align", it.align) })
    fun clip(o: JSONObject): Clip { val g = o.optJSONArray("grade")
        fun q(i: Int): Float { return g?.optDouble(i, 0.0)?.toFloat() ?: 0f }
        val s = o.optJSONObject("style") ?: JSONObject(); val h = o.optJSONArray("hide") ?: JSONArray()
        return Clip(o.getLong("id"), o.getString("kind"), o.optString("name"), o.optString("path"), o.getInt("start"), o.getInt("len"), o.optDouble("in", 0.0).toFloat(), o.optDouble("src", 0.0).toFloat(), o.optDouble("speed", 1.0).toFloat(), o.optBoolean("rev"), o.optBoolean("loop"),
            chan(o, "x", 0f), chan(o, "y", 0f), chan(o, "scale", 1f), chan(o, "rot", 0f), chan(o, "alpha", 1f), chan(o, "volume", 1f), o.optInt("fin"), o.optInt("fout"), o.optBoolean("duck"),
            o.optString("trans", "cut"), o.optInt("tlen", 12), o.optString("blend", "normal"), o.optString("mask", "none"), o.optBoolean("flip"), o.optBoolean("fill"), Grade(q(0), q(1), q(2), q(3), q(4), q(5), q(6), q(7)), o.optInt("kc"), o.optDouble("kt", 0.25).toFloat(),
            o.optBoolean("clear"), (0 until h.length()).map { h.getLong(it) }, o.optInt("color", 0xFF1B2430.toInt()), o.optString("text"),
            TitleStyle(s.optString("font", "lalezar"), s.optDouble("size", 0.11).toFloat(), s.optInt("color", -1), s.optInt("stroke"), s.optDouble("sw", 0.0).toFloat(), s.optInt("box"), s.optBoolean("shadow", true), s.optString("anim", "pop"), s.optInt("align", 1))) }
}

/** ملفات الأفلام: كل فيلم ملف، والحفظ بخطوتين حتى ما ينكسر إذا انقطع. */
object Films {
    class Entry(val file: File, val film: Film)
    fun dir(ctx: Context) = File(ctx.filesDir, "films").apply { mkdirs() }
    fun media(ctx: Context) = File(dir(ctx), "media").apply { mkdirs() }
    fun list(ctx: Context): List<Entry> {
        // المونتاج القديم يتحول مرة وحدة، والملف القديم يبقى مكانه
        val old = File(Montage.dir(ctx), "current.json"); val mark = File(dir(ctx), ".old_montage")
        if (old.isFile && !mark.exists()) { runCatching { val m = Montage.load(ctx); if (m.items.isNotEmpty()) save(File(dir(ctx), "montage.json"), Film.from(m)) }; mark.writeText("1") }
        return dir(ctx).listFiles { f -> f.extension == "json" }.orEmpty().sortedByDescending { it.lastModified() }.mapNotNull { f -> runCatching { Entry(f, load(f)) }.getOrNull() }
    }
    fun create(ctx: Context, f: Film): File = File(dir(ctx), "film_${System.currentTimeMillis()}.json").also { save(it, f) }
    fun load(f: File) = Film.fromJson(JSONObject(f.readText()))
    fun save(to: File, f: Film) { val t = File(to.path + ".tmp"); t.writeText(f.toJson().toString()); if (!t.renameTo(to)) { t.copyTo(to, overwrite = true); t.delete() } }
}
