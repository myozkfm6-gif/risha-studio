package com.risha.studio.export

/** تعديلات المقاطع على الخط الزمني (مثل برامج المونتاج). دوال صافية: تاخذ القائمة وترجع قائمة جديدة. */
object AudioEdit {
    private const val MIN = 1f // أقل طول مقطع بالإطارات

    private fun List<AudioClip>.swap(id: Long, f: (AudioClip) -> AudioClip) = map { if (it.id == id) f(it) else it }

    /** يقسم المقطع عند إطار. [file] طول ملف الصوت بالثواني. */
    fun split(clips: List<AudioClip>, id: Long, frame: Float, fps: Int, file: Float): List<AudioClip> {
        val c = clips.firstOrNull { it.id == id } ?: return clips
        val at = frame - c.start
        if (at < MIN || at > c.frames(file, fps) - MIN) return clips
        val used = at / fps * c.speed
        val a = c.copy(len = used, fadeOut = 0f)
        val b = c.copy(id = 0, start = frame, trim = c.trim + used, len = c.source(file) - used, fadeIn = 0f)
        return clips.flatMap { if (it.id == id) listOf(a, b) else listOf(it) }
    }

    /** يسحب بداية المقطع لإطار جديد: النهاية تبقى بمكانها. */
    fun trimStart(clips: List<AudioClip>, id: Long, frame: Float, fps: Int, file: Float): List<AudioClip> = clips.swap(id) { c ->
        val end = c.start + c.frames(file, fps)
        // ما نرجع أقدم من أول الملف ولا قبل الإطار صفر
        val lowest = maxOf(0f, c.start - c.trim / c.speed * fps)
        val to = frame.coerceIn(lowest, maxOf(lowest, end - MIN))
        val used = (to - c.start) / fps * c.speed
        c.copy(start = to, trim = (c.trim + used).coerceAtLeast(0f), len = c.source(file) - used)
    }

    /** يسحب نهاية المقطع لإطار. */
    fun trimEnd(clips: List<AudioClip>, id: Long, frame: Float, fps: Int, file: Float): List<AudioClip> = clips.swap(id) { c ->
        val want = (frame - c.start).coerceAtLeast(MIN) / fps * c.speed
        c.copy(len = minOf(want, file - c.trim))
    }

    fun move(clips: List<AudioClip>, id: Long, start: Float): List<AudioClip> = clips.swap(id) { it.copy(start = start.coerceAtLeast(0f)) }

    /** يحذف المقطع ويقرّب الي بعده بنفس المسار حتى ما يبقى فراغ. */
    fun rippleDelete(clips: List<AudioClip>, id: Long, fps: Int, file: Float): List<AudioClip> {
        val c = clips.firstOrNull { it.id == id } ?: return clips
        val size = c.frames(file, fps)
        return clips.filter { it.id != id }.map { if (it.owner == c.owner && it.role == c.role && it.start >= c.start) it.copy(start = (it.start - size).coerceAtLeast(c.start)) else it }
    }

    /** نسخة ورا المقطع مباشرة. */
    fun duplicate(clips: List<AudioClip>, id: Long, fps: Int, file: Float): List<AudioClip> {
        val c = clips.firstOrNull { it.id == id } ?: return clips
        return clips + c.copy(id = 0, start = c.start + c.frames(file, fps))
    }
}
