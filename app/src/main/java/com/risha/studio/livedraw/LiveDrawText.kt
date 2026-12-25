package com.risha.studio.livedraw

import android.content.Context
import com.risha.studio.ui.Lang

/** نصوص الرسم الحي بـ14 لغة (assets/livedraw.txt). منفصلة عن المحرك: التحليل ما يعرف أي لغة، ومفاتيحه ثابتة. */
class LiveText private constructor(private val rows: Map<String, List<String>>, val lang: String) {
    private val at = LANGS.indexOf(lang).coerceAtLeast(0)
    operator fun get(k: String): String = rows[k]?.get(at) ?: k
    val rtl get() = lang == "ar" || lang == "fa"
    fun with(l: String) = LiveText(rows, l)
    fun nameOf(l: String) = rows.getValue("language")[LANGS.indexOf(l)]

    private fun named(prefix: String, key: String): String? {
        var base = key; var tail = ""
        if (rows.containsKey(prefix + base)) return this[prefix + base]
        Regex("_(\\d+)$").find(base)?.let { base = base.dropLast(it.value.length); tail = " " + it.groupValues[1] }
        val side = when { base.endsWith("_l") -> "left"; base.endsWith("_r") -> "right"; else -> null }
        if (side != null) base = base.dropLast(2)
        return if (rows.containsKey(prefix + base)) this[prefix + base] + (side?.let { " · " + this[it] } ?: "") + tail else null
    }
    /** اسم جزء من مفتاحه بالمحرك: arm_lower_l_2 ← «الساعد · يسار 2». */
    fun part(key: String?): String = key?.let { named("p_", it) } ?: key.orEmpty()
    fun joint(key: String): String = named("j_", key) ?: key

    companion object {
        val LANGS = listOf("ar", "en", "fr", "es", "de", "it", "pt", "ru", "zh", "ja", "ko", "tr", "fa", "hi")
        private const val KEY = "livedraw_lang"
        fun load(ctx: Context): LiveText {
            val rows = HashMap<String, List<String>>()
            ctx.assets.open("livedraw.txt").bufferedReader().useLines { l -> l.drop(1).forEach { val c = it.split('|'); if (c.size == LANGS.size + 1) rows[c[0]] = c.drop(1) } }
            val saved = ctx.getSharedPreferences("risha", 0).getString(KEY, null)
            val device = ctx.resources.configuration.locales[0]?.language
            // لغة المستخدم بهالشاشة، وإلا لغة ريشة، وإذا ريشة إنكليزي ولغة الجهاز عندنا ناخذها
            val lang = saved ?: if (!Lang.english) "ar" else device?.takeIf { it in LANGS && it != "ar" } ?: "en"
            return LiveText(rows, lang)
        }
        fun save(ctx: Context, lang: String) = ctx.getSharedPreferences("risha", 0).edit().putString(KEY, lang).apply()
    }
}
