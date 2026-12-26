package com.risha.studio.engine

import android.app.ActivityManager
import android.content.Context

/** حدود الذاكرة حسب الجهاز: الضعيف يحتفظ بصور أقل مفتوحة، والقوي أكثر. النتيجة المرسومة نفسها. */
object Mem {
    /** صورة انرسمت خلال هالمدة (ملي ثانية) ما تنشال. */
    const val FRESH = 1500L
    @Volatile var imageBudget = 192L shl 20
    /** نقاط الأشكال المحفوظة لكل رسّام، وأرقام قوائم رسم الإطارات (حتى الإعادة ما تحسب من جديد). */
    val shapePoints get() = (imageBudget / 1024).toInt().coerceIn(60_000, 500_000)
    val listFloats get() = (imageBudget / 40).toInt().coerceIn(1_500_000, 12_000_000)
    private val watched = java.util.WeakHashMap<Any, (Any) -> Unit>()

    fun init(ctx: Context) {
        val am = ctx.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager ?: return
        val mi = ActivityManager.MemoryInfo().also { am.getMemoryInfo(it) }
        if (mi.totalMem > 0) imageBudget = (mi.totalMem / if (am.isLowRamDevice) 14 else 8).coerceIn(64L shl 20, 700L shl 20)
    }

    @Suppress("UNCHECKED_CAST")
    fun <T : Any> watch(o: T, drop: (T) -> Unit) = synchronized(watched) { watched[o] = drop as (Any) -> Unit }

    /** أندرويد طلب ذاكرة (أو خلصت): كل المخازن المؤقتة تنشال وتنبني من جديد وقت الحاجة. المشروع نفسه ما ينمس. */
    fun trim() { com.risha.studio.market.Market.trim(); val l = synchronized(watched) { watched.entries.map { it.key to it.value } }; l.forEach { (o, f) -> runCatching { f(o) } } }
}
