package com.risha.studio.ui

/**
 * يحوّل أسماء العظام والطبقات والعصي القادمة من ملفات موهو وغيرها (إنكليزي/صيني) لعربي للعرض فقط.
 * الاسم الأصلي بالمحرك ما يتغير (الربط والبحث يبقون مثل ما هم)، فبدون أي تأثير على الحركة.
 */
object ArNames {
    // أسماء (تنكتب أول)
    private val nouns = mapOf(
        "head" to "الرأس", "neck" to "الرقبة", "eye" to "العين", "eyes" to "العيون", "brow" to "الحاجب", "brows" to "الحواجب",
        "eyebrow" to "الحاجب", "eyebrows" to "الحواجب", "mouth" to "الفم", "jaw" to "الفك", "ear" to "الأذن", "ears" to "الأذنين",
        "hair" to "الشعر", "face" to "الوجه", "nose" to "الأنف", "lip" to "الشفة", "lips" to "الشفايف", "teeth" to "السنون",
        "tooth" to "السن", "tongue" to "اللسان", "cheek" to "الخد", "chin" to "الذقن", "pupil" to "البؤبؤ", "pupils" to "البؤبؤين",
        "lid" to "الجفن", "eyelid" to "الجفن", "lash" to "الرمش", "lashes" to "الرموش", "iris" to "القزحية", "beard" to "اللحية",
        "mustache" to "الشارب", "moustache" to "الشارب", "throat" to "الحلگ", "skull" to "الجمجمة", "forehead" to "الجبهة",
        "arm" to "الذراع", "arms" to "الذراعين", "forearm" to "الساعد", "hand" to "اليد", "hands" to "الإيدين", "finger" to "الإصبع",
        "fingers" to "الأصابع", "thumb" to "الإبهام", "index" to "السبابة", "pinky" to "الخنصر", "ring" to "البنصر",
        "shoulder" to "الكتف", "elbow" to "الكوع", "wrist" to "الرسغ", "palm" to "الكف", "fist" to "القبضة", "armpit" to "الإبط",
        "spine" to "العمود الفقري", "chest" to "الصدر", "body" to "الجسم", "torso" to "الجذع", "hip" to "الورك", "hips" to "الأوراك",
        "pelvis" to "الحوض", "root" to "الجذر", "waist" to "الخصر", "belly" to "البطن", "back" to "الظهر", "butt" to "المؤخرة",
        "leg" to "الرجل", "legs" to "الرجلين", "foot" to "القدم", "feet" to "القدمين", "knee" to "الركبة", "toe" to "إصبع القدم",
        "toes" to "أصابع القدم", "thigh" to "الفخذ", "shin" to "الساق", "calf" to "بطة الرجل", "ankle" to "الكاحل", "heel" to "الكعب",
        "tail" to "الذيل", "wing" to "الجناح", "wings" to "الجناحين", "horn" to "القرن", "horns" to "القرون", "paw" to "المخلب",
        "claw" to "المخلب", "beak" to "المنقار", "fin" to "الزعنفة", "mane" to "اللبدة", "whisker" to "الشارب", "whiskers" to "الشوارب",
        "scarf" to "الوشاح", "hat" to "القبعة", "cap" to "الطاقية", "shirt" to "القميص", "skirt" to "التنورة", "dress" to "الفستان",
        "coat" to "المعطف", "sleeve" to "الكم", "collar" to "الياقة", "belt" to "الحزام", "shoe" to "الحذاء", "shoes" to "الأحذية",
        "boot" to "الجزمة", "glove" to "الكف", "glasses" to "النظارات", "pants" to "البنطرون", "hammer" to "المطرقة", "sword" to "السيف",
        "shield" to "الدرع", "bag" to "الحقيبة", "sack" to "الكيس", "leaf" to "الورقة", "leave" to "الورقة", "tree" to "الشجرة",
        "bone" to "عظمة", "bones" to "العظام", "layer" to "طبقة", "group" to "مجموعة", "shape" to "شكل", "shapes" to "الأشكال",
        "line" to "الخط", "lines" to "الخطوط", "color" to "اللون", "colour" to "اللون", "fill" to "التعبئة", "shade" to "الظل",
        "shading" to "التظليل", "shadow" to "الظل", "light" to "الضوء", "highlight" to "اللمعة", "mask" to "القناع", "texture" to "الملمس",
        "control" to "تحكم", "controls" to "التحكم", "ctrl" to "تحكم", "ctl" to "تحكم", "master" to "الرئيسي", "main" to "الرئيسي",
        "target" to "الهدف", "ik" to "هدف", "pin" to "تثبيت", "pivot" to "المحور", "handle" to "المقبض", "slider" to "المنزلق",
        "switch" to "التبديل", "action" to "الحركة", "pose" to "الوضعية", "smart" to "ذكي", "dial" to "العجلة", "bg" to "الخلفية",
        "background" to "الخلفية", "fg" to "الأمام", "foreground" to "الأمام", "camera" to "الكاميرا", "ground" to "الأرض",
        "sky" to "السماء", "cloud" to "الغيمة", "clouds" to "الغيوم", "moon" to "القمر", "sun" to "الشمس", "smoke" to "الدخان",
        "fire" to "النار", "water" to "الماي", "rock" to "الصخرة", "fruit" to "الفاكهة", "dragon" to "التنين", "knight" to "الفارس",
        "character" to "الشخصية", "char" to "الشخصية", "comp" to "التركيب", "ref" to "المرجع", "reference" to "المرجع",
        "phoneme" to "مقطع الفم", "phonemes" to "مقاطع الفم", "expression" to "التعبير", "emotion" to "المشاعر",
        "blink" to "الرمشة", "smile" to "الابتسامة", "frown" to "العبوس", "angry" to "الزعل", "sad" to "الحزن", "happy" to "الفرح",
        "surprise" to "الدهشة", "wink" to "الغمزة", "look" to "النظرة", "turn" to "اللفة", "rotation" to "الدوران", "rotate" to "الدوران",
        "squash" to "الانضغاط", "stretch" to "المط", "scale" to "الحجم", "size" to "الحجم", "weight" to "الوزن", "height" to "الطول",
        "open" to "فتح", "close" to "سد", "closed" to "مسدود", "walk" to "المشي", "run" to "الركض", "jump" to "القفز", "idle" to "الوقفة",
        "breath" to "التنفس", "breathe" to "التنفس", "talk" to "الحچي", "lipsync" to "مزامنة الفم", "element" to "عنصر",
        "elements" to "عناصر", "part" to "جزء", "piece" to "قطعة", "item" to "عنصر", "option" to "خيار", "style" to "النمط",
        "point" to "نقطة", "points" to "نقاط", "curve" to "منحنى", "vector" to "رسم", "image" to "صورة", "img" to "صورة",
        "sprite" to "صورة", "skin" to "الجلد", "eyeball" to "كرة العين", "ball" to "الكرة", "socket" to "التجويف", "shine" to "اللمعة",
        "tear" to "الدمعة", "sweat" to "العرق", "blush" to "الخجل", "freckles" to "النمش", "chain" to "السلسلة", "rope" to "الحبل",
        "jacket" to "الجاكيت", "tie" to "الربطة", "button" to "الزر", "pocket" to "الجيب", "watch" to "الساعة", "badge" to "الشارة",
        "gun" to "المسدس", "holster" to "الجراب", "staff" to "العصا", "stick" to "العصا", "cape" to "العباءة", "hood" to "القبعة",
    )
    // صفات (تنكتب بعد الاسم)
    private val adj = mapOf(
        "upper" to "العلوي", "lower" to "السفلي", "up" to "فوق", "down" to "جوه", "top" to "الأعلى", "bottom" to "الأسفل",
        "front" to "الأمامي", "rear" to "الخلفي", "inner" to "الداخلي", "outer" to "الخارجي", "mid" to "الوسط", "middle" to "الوسط",
        "center" to "الوسط", "centre" to "الوسط", "big" to "الكبير", "small" to "الصغير", "short" to "القصير", "long" to "الطويل",
        "new" to "الجديد", "old" to "القديم", "base" to "الأساس", "tip" to "الطرف", "end" to "النهاية", "start" to "البداية",
        "first" to "الأول", "second" to "الثاني", "third" to "الثالث", "full" to "الكامل", "half" to "النص", "side" to "الجانبي",
        "fk" to "مباشر", "auto" to "تلقائي", "lr" to "يمين ويسار", "ud" to "فوق وجوه", "io" to "داخل وخارج", "fb" to "قدام وورا",
        "x" to "أفقي", "y" to "عمودي", "z" to "العمق", "plus" to "الكامل", "bare" to "المجرد", "dark" to "الغامق", "bright" to "الفاتح",
    )
    private val sides = mapOf("l" to "يسار", "left" to "يسار", "r" to "يمين", "right" to "يمين")
    // كلمات صينية/يابانية شائعة بملفات موهو (تتبدل كنص داخل الاسم)
    private val cjk = listOf(
        "眨眼" to "الرمشة", "手型切换" to "تبديل اليد", "切换" to "التبديل", "大臂" to "الذراع العلوي", "小臂" to "الساعد",
        "小腿" to "الساق", "大腿" to "الفخذ", "腋下" to "الإبط", "身体" to "الجسم", "上身" to "الجسم العلوي", "下身" to "الجسم السفلي",
        "左右" to "يمين ويسار", "上下" to "فوق وجوه", "头部" to "الرأس", "头" to "الرأس", "眉毛" to "الحاجب", "眉" to "الحاجب",
        "眼睛" to "العين", "眼" to "العين", "嘴巴" to "الفم", "嘴" to "الفم", "耳朵" to "الأذن", "耳" to "الأذن", "头发" to "الشعر",
        "发" to "الشعر", "脸" to "الوجه", "鼻子" to "الأنف", "鼻" to "الأنف", "笑" to "الابتسامة", "手" to "اليد", "脚" to "القدم",
        "腿" to "الرجل", "臂" to "الذراع", "肩" to "الكتف", "腰" to "الخصر", "胸" to "الصدر", "颈" to "الرقبة", "脖子" to "الرقبة",
        "身" to "الجسم", "左" to "يسار", "右" to "يمين", "上" to "فوق", "下" to "جوه", "前" to "قدام", "后" to "ورا", "转" to "اللفة",
        "旅行少女" to "البنت المسافرة", "少女" to "البنت", "帽子" to "القبعة", "衣服" to "الملابس", "裙子" to "التنورة", "鞋" to "الحذاء",
        "影子" to "الظل", "阴影" to "الظل", "线" to "الخط", "色" to "اللون", "部" to "",
    )
    private val latin = Regex("[A-Za-z]")
    private val cache = java.util.concurrent.ConcurrentHashMap<String, String>()

    /** الاسم بالعربي (إذا بيه حروف إنكليزية أو صينية)، وغيره يرجع مثل ما هو. */
    fun ar(name: String): String {
        if (name.isBlank() || Lang.english) return name
        if (!latin.containsMatchIn(name) && name.none { it.code in 0x3040..0x9FFF }) return name
        return cache.getOrPut(name) { translate(name) }
    }

    private fun translate(src: String): String {
        var s = src
        for ((k, v) in cjk) if (s.contains(k)) s = s.replace(k, " $v ")
        // تقطيع: _ - . / مسافات، وحدود الحروف الكبيرة (UpperArmL)، وبين الأرقام والحروف
        val spaced = s.replace(Regex("([a-z])([A-Z])"), "$1 $2").replace(Regex("([A-Z]+)([A-Z][a-z])"), "$1 $2")
            .replace(Regex("([A-Za-z])([0-9])"), "$1 $2").replace(Regex("([0-9])([A-Za-z])"), "$1 $2")
        val toks = spaced.split(Regex("[\\s_\\-./|:()\\[\\]]+")).filter { it.isNotBlank() }
        val n = mutableListOf<String>(); val a = mutableListOf<String>(); val side = mutableListOf<String>(); val num = mutableListOf<String>()
        for (t in toks) {
            val w = t.lowercase()
            when {
                t.all { it.isDigit() } -> num += t.trimStart('0').ifEmpty { "0" }
                w == "b" && toks.size == 2 && toks[1].all { it.isDigit() } -> n += "عظمة"
                sides.containsKey(w) && (w.length > 1 || toks.size > 1) -> side += sides.getValue(w)
                nouns.containsKey(w) -> n += nouns.getValue(w)
                nouns.containsKey(w.removeSuffix("s")) -> n += nouns.getValue(w.removeSuffix("s"))
                adj.containsKey(w) -> a += adj.getValue(w)
                // بادئة يسار/يمين ملصوقة (LArm، RLeg، armL)
                w.length > 2 && (w[0] == 'l' || w[0] == 'r') && nouns.containsKey(w.substring(1)) -> { n += nouns.getValue(w.substring(1)); side += sides.getValue(w[0].toString()) }
                w.length > 2 && (w.last() == 'l' || w.last() == 'r') && nouns.containsKey(w.dropLast(1)) -> { n += nouns.getValue(w.dropLast(1)); side += sides.getValue(w.last().toString()) }
                // عظمة موهو بدون اسم: B12
                w.length > 1 && w[0] == 'b' && w.drop(1).all { it.isDigit() } -> { n += "عظمة"; num += w.drop(1) }
                latin.containsMatchIn(t) -> n += translit(t)
                else -> n += t
            }
        }
        val out = (n + a + side + num).joinToString(" ").replace(Regex("\\s+"), " ").trim()
        return out.ifBlank { src }
    }

    /** كلمة ما نعرفها: نكتبها بحروف عربية (مثل الأسماء: Milo → ميلو). */
    private fun translit(w: String): String {
        val x = w.lowercase()
        val sb = StringBuilder(); var i = 0
        val di = listOf("sh" to "ش", "ch" to "تش", "th" to "ث", "kh" to "خ", "gh" to "غ", "ph" to "ف", "oo" to "و", "ee" to "ي", "ou" to "و", "ck" to "ك", "qu" to "كو")
        while (i < x.length) {
            val two = if (i + 1 < x.length) x.substring(i, i + 2) else ""
            val d = di.firstOrNull { it.first == two }
            if (d != null) { sb.append(d.second); i += 2; continue }
            val c = x[i]
            sb.append(when (c) {
                'a' -> if (i == 0) "ا" else "ا"; 'b' -> "ب"; 'c' -> "ك"; 'd' -> "د"; 'e' -> if (i == x.length - 1) "ي" else (if (i == 0) "ا" else "ي")
                'f' -> "ف"; 'g' -> "ج"; 'h' -> "ه"; 'i' -> if (i == 0) "ا" else "ي"; 'j' -> "ج"; 'k' -> "ك"; 'l' -> "ل"; 'm' -> "م"
                'n' -> "ن"; 'o' -> if (i == 0) "او" else "و"; 'p' -> "ب"; 'q' -> "ق"; 'r' -> "ر"; 's' -> "س"; 't' -> "ت"
                'u' -> if (i == 0) "او" else "و"; 'v' -> "ف"; 'w' -> "و"; 'x' -> "كس"; 'y' -> "ي"; 'z' -> "ز"
                else -> c.toString()
            })
            i++
        }
        return sb.toString()
    }
}
