package com.risha.studio.assistant

import com.risha.studio.engine.EngineError
import com.risha.studio.engine.Project
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.home.ProjectStore
import org.json.JSONObject

/**
 * مساعد ريشة: يفهم أوامر التحريك بالعربي وينفذها بأدوات المحرك الحقيقية
 * (فتح المشروع بالرقم، بناء الهيكل إذا ماكو، ضبط المدة، كتابة الحركة الجاهزة، الحفظ).
 */
object RishaAssistant {
    data class Plan(
        val project: Int?, val preset: String, val seconds: Int?, val direction: Int, val across: Boolean, val strength: Float,
    )

    private val PRESET_WORDS = listOf(
        "walk_in_place" to listOf("بمكانه", "بمكانها", "بمكان", "في مكانه", "في مكانها"),
        "getup" to listOf("يگوم من الارض", "تگوم من الارض", "گومه من الارض", "يقوم من الارض", "تقوم من الارض", "ينهض", "تنهض"),
        "fall" to listOf("وقوع", "يوگع", "توگع", "يوقع", "توقع", "يطيح", "تطيح", "يسقط", "تسقط"),
        "stairs" to listOf("درج", "سلم"),
        "pickup" to listOf("ياخذ من الارض", "تاخذ من الارض", "غرض من الارض", "يشيل من الارض", "تشيل من الارض", "يلتقط", "تلتقط"),
        "sit" to listOf("قعده", "يگعد", "تگعد", "يقعد", "تقعد", "يجلس", "تجلس", "جلوس"),
        "dance" to listOf("رقص", "يرقص", "ترقص"),
        "run" to listOf("ركض", "يركض", "تركض", "اركض", "يجري", "تجري", "ركضة"),
        "jump" to listOf("قفز", "يقفز", "تقفز", "قفزة", "ينط عالي"),
        "wave" to listOf("تلويح", "يلوح", "تلوح", "يأشر", "تأشر", "يسلم", "تسلم", "باي"),
        "nod" to listOf("هز الراس", "هز الرأس", "يهز راسه", "تهز راسها", "يومي", "اومأ"),
        "tail_wag" to listOf("ذيل", "ذيله", "ذيلها"),
        "flap" to listOf("رفرف", "يرفرف", "ترفرف", "يطير", "تطير", "جناح", "اجنحة", "أجنحة"),
        "bounce" to listOf("نط", "ينط", "تنط", "نطنط", "مط وضغط"),
        "idle" to listOf("تنفس", "يتنفس", "تتنفس", "واقف", "وقوف", "واقفة"),
        "walk" to listOf("مشي", "يمشي", "تمشي", "امشي", "مشية", "خطوات", "يتمشى", "تتمشى"),
    )

    fun normalizeDigits(s: String) = s.map { c ->
        when (c) { in '٠'..'٩' -> '0' + (c - '٠'); in '۰'..'۹' -> '0' + (c - '۰'); else -> c }
    }.joinToString("")

    fun parse(raw: String): Plan? {
        val t = normalizeDigits(raw).replace("أ", "ا").replace("إ", "ا").replace("آ", "ا").replace("ة", "ه").lowercase()
        val preset = PRESET_WORDS.firstOrNull { (_, ws) -> ws.any { w -> t.contains(w.replace("أ", "ا").replace("ة", "ه")) } }?.first ?: return null
        val project = Regex("(?:مشروع|المشروع|project)\\s*(?:رقم|number|#)?\\s*(\\d+)").find(t)?.groupValues?.get(1)?.toIntOrNull()
            ?: Regex("رقم\\s*(\\d+)").find(t)?.groupValues?.get(1)?.toIntOrNull()
        val seconds = Regex("(\\d+)\\s*(?:ثواني|ثانيه|ثوان|ثانيا|ثا|sec|s\\b)").find(t)?.groupValues?.get(1)?.toIntOrNull()
            ?: Regex("(?:مده|لمده|مدته)\\s*(\\d+)").find(t)?.groupValues?.get(1)?.toIntOrNull()
            ?: if (t.contains("دقيقه")) 60 else null
        val dir = when { t.contains("يسار") || t.contains("لليسار") -> -1; t.contains("يمين") || t.contains("لليمين") -> 1; else -> 0 }
        val across = preset in setOf("walk", "run") && !t.contains("شوي") &&
            (t.contains("للامام") || t.contains("الامام") || t.contains("بدايه") || t.contains("نهايه") || t.contains("عبر") || t.contains("اللوحه") || seconds != null)
        val strength = when { t.contains("بقوه") || t.contains("كلش") || t.contains("سريع") -> 1.4f; t.contains("هادي") || t.contains("خفيف") || t.contains("بطيء") || t.contains("بطيئ") -> 0.7f; else -> 1f }
        return Plan(project, preset, seconds, dir, across, strength)
    }

    data class Result(val ok: Boolean, val text: String, val project: Project? = null)

    /** ينفذ الخطة على مشروع مفتوح (أو يفتحه بالرقم). كل التعديلات بمعاملة واحدة: تراجع واحد يرجّع كلشي. */
    fun run(plan: Plan, store: ProjectStore, open: Project?): Result {
        val p = when {
            plan.project != null -> {
                val e = store.byNumber(plan.project) ?: return Result(false, "ما لقيت مشروع رقم ${plan.project}. أرقام مشاريعك: " + store.list().sortedBy { it.number }.joinToString("، ") { "${it.number} (${it.name})" })
                if (open?.file == e.file) open else Project.open(e.file).first
            }
            open != null -> open
            else -> return Result(false, "حدد رقم المشروع، مثلاً: «حرك مشروع رقم 1 وخلي الشخصية تمشي 10 ثواني».")
        }
        val log = StringBuilder()
        try {
            p.begin()
            val s = p.summary
            if (s.bones.isEmpty()) {
                val r = p.call("auto_build_skeleton", obj("replace" to false)) as JSONObject
                log.append("• بنيت الهيكل تلقائياً: ${r.getJSONObject("report").getJSONArray("bones").length()} عظمة.\n")
            }
            val frames = plan.seconds?.let { it * s.fps } ?: s.frames
            if (frames != s.frames) { p.exec(cmd("set_doc", "frames" to frames)); log.append("• المدة صارت ${plan.seconds} ثانية ($frames إطار).\n") }
            val r = p.call("apply_preset", obj("name" to plan.preset, "from" to 0, "to" to frames - 1, "across" to plan.across,
                "direction" to plan.direction, "strength" to plan.strength.toDouble())) as JSONObject
            p.commit()
            log.append("• كتبت حركة «${NAMES[plan.preset]}»: ${r.getInt("keys")} مفتاح على ${r.getInt("bones")} عظمة")
            if (r.optDouble("distance", 0.0) > 0) log.append("، المسافة ${r.getDouble("distance").toInt()} بكسل")
            log.append(".\n")
            val w = r.getJSONArray("warnings"); for (i in 0 until w.length()) log.append("⚠ ${w.getString(i)}\n")
            p.save(); store.writeThumb(p)
            log.append("• انحفظ المشروع.")
            return Result(true, log.toString(), p)
        } catch (e: EngineError) {
            runCatching { p.rollback() }
            if (p !== open) p.close()
            return Result(false, "ما كدرت أنفذ: ${e.message}")
        }
    }

    val NAMES = mapOf("walk" to "مشي للأمام", "run" to "ركض", "walk_in_place" to "مشي بمكانه", "jump" to "قفز", "wave" to "تلويح",
        "idle" to "وقوف وتنفّس", "nod" to "هز الرأس", "tail_wag" to "هز الذيل", "flap" to "رفرفة", "bounce" to "نطّ كرتوني",
        "sit" to "قعدة", "stairs" to "صعود درج", "pickup" to "ياخذ غرض من الأرض", "dance" to "رقص", "fall" to "وقوع", "getup" to "گومة من الأرض")

    fun describe(plan: Plan) = buildString {
        append("فهمت: ")
        plan.project?.let { append("مشروع رقم $it، ") }
        append("حركة «${NAMES[plan.preset]}»")
        plan.seconds?.let { append(" لمدة $it ثانية") }
        if (plan.across) append("، من بداية اللوحة لنهايتها")
        if (plan.direction != 0) append(if (plan.direction > 0) "، لليمين" else "، لليسار")
    }
}
