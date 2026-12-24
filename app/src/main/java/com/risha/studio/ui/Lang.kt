package com.risha.studio.ui

import android.content.Context
import androidx.compose.material3.LocalTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit

/**
 * لغة الواجهة. العربي هو الأصل ومكتوب بالكود: بالعربي ما ينقرا أي ملف وما ينحسب أي شي (فحص متغير واحد).
 * الإنكليزي ملف نص صغير (assets/en.tsv) ينقرا أول مرة بس، والنتائج تنحفظ حتى ما تنعاد. المحرك ما يعرف عن اللغة شي.
 */
object Lang {
    var english by mutableStateOf(false)
        private set
    private var plain: HashMap<String, String> = HashMap(0)
    private var templates: List<Template> = emptyList()
    private var tails: List<Pair<String, String>> = emptyList()
    private var heads: List<Pair<String, String>> = emptyList()
    private val cache = object : LinkedHashMap<String, String>(256, 0.75f, true) {
        override fun removeEldestEntry(e: MutableMap.MutableEntry<String, String>) = size > 1500
    }

    /** قطع القالب الثابتة، والترجمة. الأطول ثابتاً ينجرب أول. */
    private class Template(val parts: List<String>, val order: List<Int>, val out: String) { val weight = parts.sumOf { it.length } }

    fun chosen(ctx: Context) = ctx.getSharedPreferences("risha", 0).contains("lang")
    fun load(ctx: Context) { apply(ctx, ctx.getSharedPreferences("risha", 0).getString("lang", "ar") == "en") }
    fun set(ctx: Context, en: Boolean) {
        ctx.getSharedPreferences("risha", 0).edit().putString("lang", if (en) "en" else "ar").apply()
        apply(ctx, en)
    }

    private fun apply(ctx: Context, en: Boolean) {
        if (en && plain.isEmpty()) runCatching { read(ctx.assets.open("en.tsv").bufferedReader().readText()) }
        english = en && plain.isNotEmpty()
    }

    private val hole = Regex("\\{(\\d)\\}")
    private fun read(t: String) {
        val p = HashMap<String, String>(4096); val ts = ArrayList<Template>()
        t.lineSequence().forEach { l ->
            val i = l.indexOf('\t'); if (i <= 0) return@forEach
            val a = l.substring(0, i).replace('⏎', '\n'); val b = l.substring(i + 1).replace('⏎', '\n')
            if (hole.containsMatchIn(a)) ts.add(Template(a.split(hole), hole.findAll(a).map { it.groupValues[1].toInt() }.toList(), b)) else p[a] = b
        }
        templates = ts.sortedByDescending { it.weight }
        tails = p.entries.filter { it.key[0] == ' ' || it.key[0] == '،' }.map { it.key to it.value }.sortedByDescending { it.first.length }
        heads = p.entries.filter { it.key.length > 3 && it.key.last().let { c -> c == ' ' || c == '\n' } }.map { it.key to it.value }.sortedByDescending { it.first.length }
        plain = p
    }

    private fun arabic(s: String): Boolean { for (c in s) if (c in '\u0621'..'\u06FF') return true; return false }

    fun tr(s: String): String {
        if (!english || !arabic(s)) return s
        plain[s]?.let { return it }
        synchronized(cache) { cache[s] }?.let { return it }
        val r = find(s, 0)
        synchronized(cache) { cache[s] = r }
        return r
    }

    private fun find(s: String, depth: Int): String {
        if (!arabic(s)) return s
        plain[s]?.let { return it }
        if (depth > 5) return s
        for (t in templates) {
            val args = match(t.parts, s) ?: continue
            val vals = arrayOfNulls<String>(10)
            t.order.forEachIndexed { i, n -> if (n < 10) vals[n] = find(args[i], depth + 1) }
            return hole.replace(t.out) { m -> vals[m.groupValues[1].toInt()] ?: "" }
        }
        for ((k, v) in tails) if (s.length > k.length && s.endsWith(k)) return find(s.dropLast(k.length), depth + 1) + v
        for ((k, v) in heads) if (s.length > k.length && s.startsWith(k)) return v + find(s.drop(k.length), depth + 1)
        for (sep in SEPS) if (s.contains(sep)) return s.split(sep).joinToString(if (sep == "، ") ", " else sep) { find(it, depth + 1) }
        val trimmed = s.trim()
        if (trimmed.length != s.length) return s.replace(trimmed, find(trimmed, depth + 1))
        // «طبقة 3»، «▶ تشغيل»: رقم أو رمز وحده بالطرف
        val i = s.indexOfFirst { it in '\u0621'..'\u06FF' }; val j = s.indexOfLast { it in '\u0621'..'\u06FF' }
        plain[s.substring(i, j + 1)]?.let { return s.substring(0, i) + it + s.substring(j + 1) }
        return s
    }
    private val SEPS = listOf("\n", " · ", " — ", "، ")

    private fun match(parts: List<String>, s: String): List<String>? {
        if (!s.startsWith(parts[0]) || !s.endsWith(parts.last()) || s.length < parts.sumOf { it.length }) return null
        val out = ArrayList<String>(parts.size - 1); var at = parts[0].length
        for (k in 1 until parts.size) {
            val e = if (k == parts.size - 1) s.length - parts[k].length else s.indexOf(parts[k], at)
            if (e < at) return null
            val a = s.substring(at, e)
            // المتغير ما يعبر سطر: حتى القالب القصير ما يبلع رسالة كاملة
            if (a.contains('\n') && !parts.any { it.contains('\n') }) return null
            out.add(a); at = e + parts[k].length
        }
        return out
    }
}

fun tr(s: String): String = Lang.tr(s)

/** نفس نص Material، بس يمر على اللغة. */
@Composable
fun Text(
    text: String, modifier: Modifier = Modifier, color: Color = Color.Unspecified, fontSize: TextUnit = TextUnit.Unspecified,
    fontStyle: FontStyle? = null, fontWeight: FontWeight? = null, fontFamily: FontFamily? = null, letterSpacing: TextUnit = TextUnit.Unspecified,
    textDecoration: TextDecoration? = null, textAlign: TextAlign? = null, lineHeight: TextUnit = TextUnit.Unspecified,
    overflow: TextOverflow = TextOverflow.Clip, softWrap: Boolean = true, maxLines: Int = Int.MAX_VALUE, minLines: Int = 1,
    onTextLayout: ((TextLayoutResult) -> Unit)? = null, style: TextStyle = LocalTextStyle.current,
) = androidx.compose.material3.Text(if (Lang.english) Lang.tr(text) else text, modifier, color, null, fontSize, fontStyle, fontWeight, fontFamily, letterSpacing,
    textDecoration, textAlign, lineHeight, overflow, softWrap, maxLines, minLines, onTextLayout, style)

/** اختيار اللغة: بالإعدادات وبأول فتح للتطبيق. */
@Composable
fun LangChooser(compact: Boolean = false) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    if (!compact) {
        Text("لغة الواجهة", fontWeight = FontWeight.Bold)
        Text("العربية أو الإنكليزية. أسماء مشاريعك وطبقاتك ما تتغير.", fontSize = androidx.compose.ui.unit.TextUnit(12f, androidx.compose.ui.unit.TextUnitType.Sp), color = Brand.Muted)
    }
    androidx.compose.foundation.layout.Row(horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(androidx.compose.ui.unit.Dp(6f))) {
        listOf(false to "العربية", true to "English").forEach { (en, l) ->
            androidx.compose.material3.FilterChip(Lang.english == en, { Lang.set(ctx, en) }, { androidx.compose.material3.Text(l) })
        }
    }
}
