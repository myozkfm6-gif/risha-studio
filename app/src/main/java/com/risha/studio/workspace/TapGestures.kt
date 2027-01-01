package com.risha.studio.workspace

import kotlin.math.abs

/** لمسات الأصابع على اللوحة: نقرة بإصبعين تراجع، بثلاثة إعادة، بأربعة تشغيل؛ وسحب بثلاثة يقلّب الرسمات. */
object TapGestures {
    const val TAP_MS = 300L

    enum class Tap { Undo, Redo, Play }

    /** [moved] أبعد مسافة تحركها أي إصبع. null = مو نقرة. */
    fun tap(fingers: Int, ms: Long, moved: Float, slop: Float): Tap? = when {
        ms > TAP_MS || moved > slop -> null
        fingers == 2 -> Tap.Undo
        fingers == 3 -> Tap.Redo
        fingers == 4 -> Tap.Play
        else -> null
    }

    /** الإطار الي يوصله التقليب: [steps] رسمة من [origin]. [cells] بدايات الرسمات، وإذا أقل من اثنين نقلّب إطار إطار. */
    fun flip(cells: List<Int>, frames: Int, origin: Int, steps: Int): Int {
        if (cells.size < 2) return (origin + steps).coerceIn(0, (frames - 1).coerceAtLeast(0))
        val sorted = cells.sorted()
        val at = sorted.indexOfLast { it <= origin }.coerceAtLeast(0)
        return sorted[(at + steps).coerceIn(0, sorted.size - 1)]
    }

    fun far(dx: Float, dy: Float): Float = maxOf(abs(dx), abs(dy))
}

fun WorkState.tapped(t: TapGestures.Tap) {
    when (t) {
        TapGestures.Tap.Undo -> { if (project.summary.canUndo) { run { project.undo() }; refreshBox() } }
        TapGestures.Tap.Redo -> { run { project.redo() }; refreshBox() }
        TapGestures.Tap.Play -> playing = !playing
    }
}
