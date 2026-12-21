// أداة تصدير شخصيات شخبط الأصلية (Mascots + Cast) مع حركاتها إلى JSON وسيط تقراه tools/import_shakhbat.py.
// تنسخ مؤقتاً إلى shakhbat-studio/mersam-core/src/test/kotlin وتشتغل كاختبار JVM:
//   RISHA_DUMP=/path/out ./gradlew :mersam-core:test --tests DumpForRisha --offline
import com.shakhbat.rig.*
import java.io.File
import org.junit.Test

class DumpForRisha {
    private fun j(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""
    private fun f(v: Float) = if (v.isFinite()) "%.4f".format(java.util.Locale.ROOT, v) else "0"

    private fun cmdsJson(cmds: List<PathCmd>): String = cmds.joinToString(",", "[", "]") { c ->
        when (c) {
            is PathCmd.M -> "[\"M\",${f(c.x)},${f(c.y)}]"
            is PathCmd.L -> "[\"L\",${f(c.x)},${f(c.y)}]"
            is PathCmd.C -> "[\"C\",${f(c.x1)},${f(c.y1)},${f(c.x2)},${f(c.y2)},${f(c.x)},${f(c.y)}]"
            PathCmd.Z -> "[\"Z\"]"
        }
    }

    /** حركات كل شخصية: كل وحدة مقطع مستقل (المشي بالمكان، الجذر ثابت أفقياً). */
    private fun clips(): List<Pair<String, Clip>> {
        fun idle() = Motion.breathe(4f, 2f) with Motion.blink(1.3f) with Motion.expression("smile")
        fun walk() = Motion.walk(0f, 46f * 8, 46f) with Motion.blink(1.0f)
        fun talk(): Clip = Clip().apply {
            val seq = listOf("A", "E", "O", "M", "A", "U", "E", "rest", "O", "A", "M", "E", "smile")
            seq.forEachIndexed { i, m -> att("mouth", 0.14f * i + 0.2f, m) }
            key("head", Prop.ROTATE, 0f, 0f); key("head", Prop.ROTATE, 0.6f, 5f); key("head", Prop.ROTATE, 1.2f, -4f); key("head", Prop.ROTATE, 1.9f, 3f); key("head", Prop.ROTATE, 2.4f, 0f)
            key("upperArmR", Prop.ROTATE, 0f, 0f); key("upperArmR", Prop.ROTATE, 0.5f, -55f); key("foreArmR", Prop.ROTATE, 0.5f, -40f)
            key("upperArmR", Prop.ROTATE, 1.8f, -55f); key("upperArmR", Prop.ROTATE, 2.4f, 0f); key("foreArmR", Prop.ROTATE, 2.4f, 0f)
            length = 2.6f
        } with Motion.blink(1.6f)
        fun dance(): Clip = (Motion.bounce(4, 18f, 0.5f) with Clip().apply {
            for (i in 0..4) {
                val t = i * 0.5f; val s = if (i % 2 == 0) 1f else -1f
                key("upperArmL", Prop.ROTATE, t, 120f * (if (s > 0) 1f else 0.3f)); key("upperArmR", Prop.ROTATE, t, -120f * (if (s < 0) 1f else 0.3f))
                key("body", Prop.ROTATE, t, 8f * s); key("head", Prop.ROTATE, t, -6f * s)
            }
            key("upperArmL", Prop.ROTATE, 2.4f, 0f); key("upperArmR", Prop.ROTATE, 2.4f, 0f); key("body", Prop.ROTATE, 2.4f, 0f); key("head", Prop.ROTATE, 2.4f, 0f)
            att("hand" + "L", 0f, "open")
            length = 2.4f
        }) with Motion.expression("laugh")
        fun jump() = Motion.jump(2, 90f, 0f)
        fun wave() = (Motion.wave("L", 3) with Motion.expression("smile")) with Motion.blink(0.9f)
        fun sad() = (Motion.expression("sad") with Motion.breathe(3f, 1.5f, 0.6f)) with Clip().apply { key("head", Prop.ROTATE, 0f, 0f); key("head", Prop.ROTATE, 0.8f, -12f); length = 3f }
        fun angry() = (Motion.expression("angry") with Motion.shake(0.6f, 5f)) with Clip().apply {
            for (s in listOf("L", "R")) { att("hand$s", 0.1f, "fist"); key("upperArm$s", Prop.ROTATE, 0f, 0f); key("upperArm$s", Prop.ROTATE, 0.3f, if (s == "L") 35f else -35f) }
            length = 2f
        }
        fun laugh(): Clip = Motion.expression("laugh") with Clip().apply {
            for (i in 0..8) { key("body", Prop.SCALE, i * 0.18f, 1f, if (i % 2 == 0) 1f else 1.05f); key("head", Prop.ROTATE, i * 0.18f, if (i % 2 == 0) 4f else -2f) }
            length = 1.8f
        }
        fun sit() = (Motion.sit() then Motion.blink(0.6f)) with Clip().apply { length = 2.5f }
        fun surprise() = Motion.expression("surprise", 0.3f) with Motion.jump(1, 40f, 0f) with Clip().apply { length = 2f }
        fun sleep() = Motion.expression("sleep") with Motion.breathe(4f, 2f, 1.6f)
        return listOf("idle" to idle(), "walk" to walk(), "talk" to talk(), "dance" to dance(), "jump" to jump(), "wave" to wave(),
            "sad" to sad(), "angry" to angry(), "laugh" to laugh(), "sit" to sit(), "surprise" to surprise(), "sleep" to sleep())
    }

    private fun dump(id: String, nameAr: String, about: String, data: SkeletonData, out: File) {
        val sk = Skeleton(data)
        val sb = StringBuilder()
        sb.append("{\"id\":${j(id)},\"name\":${j(nameAr)},\"about\":${j(about)},\"fps\":24,")
        sb.append("\"bones\":").append(data.bones.joinToString(",", "[", "]") { b -> "{\"name\":${j(b.name)},\"parent\":${b.parent?.let { j(it) } ?: "null"},\"label\":${j(b.label)},\"len\":${f(b.length)}}" }).append(',')
        sk.setupPose(); sk.updateWorld()
        fun mat(m: Mat) = "[${f(m.a)},${f(m.b)},${f(m.c)},${f(m.d)},${f(m.tx)},${f(m.ty)}]"
        sb.append("\"setup\":").append(sk.bones.joinToString(",", "[", "]") { mat(it.world) }).append(',')
        val skin = data.skins.first { it.name == "default" }
        sb.append("\"slots\":").append(data.slots.joinToString(",", "[", "]") { s ->
            val atts = skin.attachments[s.name].orEmpty()
            val list = atts.values.filterIsInstance<Attachment.Vector>().joinToString(",", "[", "]") { a ->
                val w = a.weights?.joinToString(",", "[", "]") { v -> v.joinToString(",", "[", "]") { "[${it.bone},${f(it.x)},${f(it.y)},${f(it.weight)}]" } } ?: "null"
                "{\"name\":${j(a.name)},\"cmds\":${cmdsJson(a.cmds)},\"fill\":${a.fill ?: "null"},\"stroke\":${a.stroke ?: "null"},\"width\":${f(a.width)},\"weights\":$w}"
            }
            "{\"name\":${j(s.name)},\"bone\":${j(s.bone)},\"color\":${s.color},\"default\":${s.attachment?.let { j(it) } ?: "null"},\"atts\":$list}"
        }).append(',')
        val fps = 24f
        sb.append("\"anims\":").append(clips().joinToString(",", "[", "]") { (name, clip) ->
            val anim = clip.toAnimation(name)
            val p = Player(sk); p.set(0, Track(anim, false))
            val n = kotlin.math.max(2, kotlin.math.ceil(anim.duration * fps).toInt() + 1)
            val frames = (0 until n).joinToString(",", "[", "]") { i ->
                p.pose(i / fps)
                val bones = sk.bones.joinToString(",", "[", "]") { mat(it.world) }
                val atts = sk.slots.joinToString(",", "[", "]") { it.attachment?.let { a -> j(a) } ?: "null" }
                "{\"w\":$bones,\"a\":$atts}"
            }
            "{\"name\":${j(name)},\"frames\":$frames}"
        })
        sb.append('}')
        File(out, "$id.json").writeText(sb.toString())
    }

    @Test fun dumpAll() {
        val out = File(System.getenv("RISHA_DUMP") ?: return).apply { mkdirs() }
        for (m in Mascots.ALL + Mascots.SKY) dump(m.id, m.nameAr, m.personalityAr, MascotBuilder.build(m), out)
        for (c in Cast.ALL) dump(c.id, c.nameAr, c.personalityAr, CharacterBuilder.build(c), out)
        for (m in Extra.ALL) dump(m.id, m.nameAr, m.personalityAr, MascotBuilder.build(m), out)
    }
}

/** شخصيات أصلية جديدة لريشة مبنية بنفس باني شخبط (شكل واحد + أطراف مطاطية + أيدي بأصابع). */
object Extra {
    private fun c(h: Long) = h.toInt()
    val ALL = listOf(
        Mascot("tuffaha", "تفاحة", "تفاحة حمرة مرحة تحب الركض الصبح.", "blob", 56f, 54f, c(0xFFD93A3A), limbs = "tube", limbR = 5.5f, handColor = c(0xFFD93A3A), extras = setOf("sprout", "cheeks")),
        Mascot("burtuqala", "برتقالة", "برتقالة نشيطة تضحك بصوت عالي.", "blob", 58f, 58f, c(0xFFFF8C1A), eyes = "dot", eyeR = 12f, extras = setOf("sprout", "cheeks")),
        Mascot("khiyara", "خيارة", "خيارة طويلة هادئة تحب الماي البارد.", "capsule", 36f, 72f, c(0xFF5DAE48), limbs = "tube", limbR = 5f, handColor = c(0xFF5DAE48), eyeR = 11f),
        Mascot("jazara", "جزرة", "جزرة سريعة تحب السباقات.", "drop", 44f, 64f, c(0xFFF2832B), extras = setOf("sprout")),
        Mascot("baydha", "بيضة", "بيضة بيضة حذرة تخاف تنكسر.", "egg", 48f, 60f, c(0xFFFFF7E8), handColor = c(0xFFFFF7E8), shoe = c(0xFF4A90D9), eyes = "dot", eyeR = 11f, extras = setOf("cheeks")),
        Mascot("kaaka", "كعكة", "كعكة وردية حلوة تحب الحفلات.", "box", 56f, 44f, c(0xFFF7A1C4), limbs = "tube", limbR = 5.5f, handColor = c(0xFFF7A1C4), extras = setOf("cheeks", "curl")),
        Mascot("thalja", "ثلجة", "ندفة ثلج زرقاء فاتحة تحب الشتاء.", "star", 62f, 62f, c(0xFFBFE6FF), handColor = c(0xFFBFE6FF), eyes = "dot", eyeR = 10f, extras = setOf("cheeks")),
        Mascot("jamra", "جمرة", "جمرة حمرة متحمسة دايماً، تولع من الفرح.", "drop", 48f, 60f, c(0xFFFF5A36), eyeR = 12f, extras = setOf("horns")),
        Mascot("ghaymat_matar", "غيمة مطر", "غيمة رصاصية حزينة بس طيبة.", "cloud", 66f, 50f, c(0xFF8C97A8), limbs = "tube", limbR = 5f, handColor = c(0xFF8C97A8), eyes = "dot", eyeR = 11f),
        Mascot("hajar", "حجورة", "حجرة رصاصية ثابتة وصبورة.", "box", 58f, 50f, c(0xFF9AA0A6), eyeR = 14f, extras = setOf("mustache"), extraColor = c(0xFF555B61)),
        Mascot("zarqa", "زرقة", "كرة زرقة تحب السباحة.", "blob", 54f, 56f, c(0xFF2E86DE), eyes = "dot", eyeR = 12f, extras = setOf("antenna", "cheeks")),
        Mascot("warda", "وردة", "وردة بنفسجية رقيقة تحب الموسيقى.", "heart", 56f, 54f, c(0xFFB46AE8), eyes = "dot", eyeR = 11f, extras = setOf("curl", "cheeks")),
        Mascot("qamar_ahmar", "شفق", "غيمة وردية بلون الغروب، حالمة.", "cloud", 62f, 50f, c(0xFFFF9EB5), handColor = c(0xFFFF9EB5), eyeR = 12f, extras = setOf("cheeks")),
        Mascot("sukkara", "سكرة", "مكعب سكر أبيض شقي.", "box", 50f, 50f, c(0xFFF8F8FF), handColor = c(0xFFF8F8FF), shoe = c(0xFFE84393), eyeR = 13f, extras = setOf("teeth")),
        Mascot("zaytoona", "زيتونة", "زيتونة خضرة غامقة حكيمة.", "egg", 46f, 58f, c(0xFF6B7F2A), eyes = "dot", eyeR = 11f, extras = setOf("sprout")),
        Mascot("qahwa", "قهوة", "حبة قهوة بنية نعسانة الصبح ونشيطة بعدين.", "capsule", 46f, 58f, c(0xFF7A4B2A), limbs = "tube", limbR = 5f, handColor = c(0xFF7A4B2A), eyeR = 12f, extras = setOf("beanie"), extraColor = c(0xFFE8A33D)),
        Mascot("nimr", "نمورة", "كرة صفرة منفوشة شجاعة مثل النمر.", "fuzzy", 56f, 58f, c(0xFFF2A93B), limbColor = c(0xFF1B1B1F), eyeR = 13f, extras = setOf("horns", "cheeks"), extraColor = c(0xFFFFFFFF)),
        Mascot("rumana", "رمانة", "رمانة حمرة غامقة كريمة، توزع حبات على الكل.", "blob", 58f, 56f, c(0xFFB0213A), limbs = "tube", limbR = 5.5f, handColor = c(0xFFB0213A), extras = setOf("crown"), extraColor = c(0xFF7A1528)),
        Mascot("asfoora", "عصفورة", "كرة صفرة صغيرة تحب الصفير.", "egg", 44f, 50f, c(0xFFFFD93B), eyes = "dot", eyeR = 10f, extras = setOf("curl", "cheeks")),
        Mascot("katkoot", "كتكوت", "كتكوت أصفر فضولي يمشي ورا الكل.", "pear", 46f, 52f, c(0xFFFFE066), handColor = c(0xFFFFB020), shoe = c(0xFFFFB020), eyes = "dot", eyeR = 10f, extras = setOf("sprout", "cheeks")),
        Mascot("doodi", "دودي", "كبسولة خضرة فسفورية تحب الحفر.", "capsule", 38f, 60f, c(0xFF9BE15D), eyeR = 12f, extras = setOf("antenna")),
        Mascot("shabah_azraq", "طيفون", "شبح أزرق فاتح لطيف يحب يلعب غميضة.", "ghost", 50f, 64f, c(0xFFCDE7FF), handColor = c(0xFFCDE7FF), shoe = c(0xFF5B7BD6), eyeY = 0.3f, extras = setOf("cheeks")),
        Mascot("barkan", "بركان", "مونستر برتقالي بقرنين، صوته عالي.", "tooth", 56f, 58f, c(0xFFFF7A1A), eyeR = 13f, extras = setOf("horns", "teeth"), extraColor = c(0xFFFFE0A3)),
        Mascot("qatqoot", "قطقوط", "كرة رصاصية بشوارب تحب النوم بالشمس.", "blob", 54f, 52f, c(0xFFB8B2A7), eyes = "dot", eyeR = 11f, extras = setOf("mustache", "cheeks"), extraColor = c(0xFF4A4540)),
        Mascot("najma_hamra", "نجمة حمرة", "نجمة حمرة رياضية تحب الكرة.", "star", 64f, 64f, c(0xFFEF4B4B), limbs = "tube", limbR = 5f, handColor = c(0xFFEF4B4B), eyeR = 10f, eyeY = 0.05f),
        Mascot("shamsa_saghira", "شميسة", "شمس صفرة صغيرة تطلع وياها الضحكة.", "sun", 54f, 54f, c(0xFFFFD23F), handColor = c(0xFFFFE680), limbs = "tube", limbR = 4.5f, eyes = "dot", eyeR = 10f, extras = setOf("cheeks")),
        Mascot("lulu", "لولو", "لؤلؤة بيضة هادئة تحب البحر.", "blob", 48f, 48f, c(0xFFEDEBF7), handColor = c(0xFFEDEBF7), shoe = c(0xFF2BB3A6), eyeR = 12f, extras = setOf("crown"), extraColor = c(0xFF9B87F5)),
        Mascot("fulfula", "فلفلة", "فلفلة خضرة حارة الطبع بس قلبها أبيض.", "pear", 46f, 62f, c(0xFF3FA34D), limbs = "tube", limbR = 5f, handColor = c(0xFF3FA34D), eyeR = 12f, extras = setOf("sprout", "teeth")),
        Mascot("kurat_thalj", "كرة ثلج", "كرة ثلج بيضة بطاقية، تحب التزلج.", "blob", 56f, 56f, c(0xFFF4F9FF), handColor = c(0xFFF4F9FF), shoe = c(0xFF3D5A80), eyes = "dot", eyeR = 11f, extras = setOf("beanie", "cheeks"), extraColor = c(0xFFE63946)),
        Mascot("banana", "موزة", "موزة صفرة مضحكة دايماً تتزحلق.", "lemon", 40f, 66f, c(0xFFFFE135), eyes = "dot", eyeR = 11f, extras = setOf("curl")),
    )
}
