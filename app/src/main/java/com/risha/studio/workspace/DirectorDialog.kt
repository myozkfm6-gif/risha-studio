package com.risha.studio.workspace

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.DialogProperties
import com.risha.studio.engine.EngineError
import com.risha.studio.engine.obj
import com.risha.studio.export.AudioMix
import com.risha.studio.export.Voice
import com.risha.studio.ui.*
import com.risha.studio.ui.Dialog
import com.risha.studio.ui.Icon
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

/** أقسام المخرج. */
enum class Stage(val label: String, val ic: Ic) {
    Move("حركة ورقص", Ic.Spark), Camera("الكاميرا", Ic.Film), Two("شخصيتين", Ic.Character), Talk("حوار وترجمة", Ic.Speak),
    Kit("أدوات الشخصية", Ic.Character), Hold("مسك وجمهور", Ic.Hook), Wear("ألوان وملابس", Ic.Palette), Sound("مخزن الأصوات", Ic.Music), Wind("الهوا", Ic.Wind),
}

private fun JSONArray.objs() = (0 until length()).map(::getJSONObject)
private fun WorkState.ask(m: String, a: JSONObject = JSONObject()): JSONArray = runCatching { project.query(m, a) as JSONArray }.getOrDefault(JSONArray())
private fun WorkState.pairs(m: String) = ask(m).objs().map { it.getString("id") to it.getString("name") }

/** حافظة الحركة: تبقى بين المشاريع حتى تنقل حركة من ملف لملف. */
object MotionClip {
    private fun file(c: Context) = File(c.filesDir, "motion_clip.json")
    fun save(c: Context, m: Any) = file(c).writeText(m.toString())
    fun load(c: Context): JSONObject? = runCatching { JSONObject(file(c).readText()) }.getOrNull()
}

/** سطر حوار: منو يحچي وشنو يگول. */
data class TalkLine(val who: String, val text: String)

/** حوار كامل: صوت كل شخصية، الفم والجسم، والكاميرا والترجمة. كله خطوة تراجع وحدة. */
suspend fun WorkState.directTalk(ctx: Context, lines: List<TalkLine>, camera: String, subs: Boolean, voices: List<Voice.Tone>?): String {
    val fps = project.summary.fps
    val names = lines.map { it.who }.distinct()
    val wavs = voices?.let { v -> withContext(Dispatchers.IO) { lines.map { l -> val f = Voice.synthesize(ctx, l.text, v[names.indexOf(l.who) % v.size]); val b = f.readBytes(); val e = AudioMix.envelope(AudioMix.decode(f), fps, 0f); f.delete(); b to e } } }
    val a = JSONArray(lines.mapIndexed { i, l -> obj("who" to l.who, "text" to l.text).apply { wavs?.let { put("amps", JSONArray(it[i].second.map { x -> x.toDouble() })) } } })
    project.begin()
    try {
        val r = withContext(Dispatchers.Default) { project.call("talk", obj("lines" to a, "from" to frame, "camera" to camera, "subtitles" to subs)) as JSONObject }
        val spans = r.getJSONArray("spans")
        wavs?.forEachIndexed { i, (b, _) -> AudioMix.add(project, "كلام: " + lines[i].text.take(18), "audio/wav", b, spans.getJSONArray(i).getInt(0).toFloat()) }
        project.commit(); if (wavs != null) audioRev++
        val quiet = r.getJSONArray("silent").length()
        return "صار الحوار: ${lines.size} جملة لحد الإطار ${r.getInt("to")}" + if (quiet > 0) "، بس $quiet شخصية ما بيها أشكال فم" else ""
    } catch (e: Exception) { project.rollback(); throw e }
}

/** يرگص على إيقاع أغنية المشروع: الإيقاع ينحسب من الصوت نفسه. */
suspend fun WorkState.songBeats(ctx: Context): Pair<Float, JSONArray> {
    val pcm = withContext(Dispatchers.IO) { AudioMix.mix(ctx, project) } ?: throw EngineError("ماكو صوت بالمشروع. ضيف أغنية من لوحة الصوت")
    return withContext(Dispatchers.Default) {
        val low = AudioMix.resample(FloatArray(pcm.size) { pcm[it].toFloat() }, AudioMix.RATE, 11025)
        val sb = StringBuilder(low.size * 6 + 40).append("{\"rate\":11025,\"pcm\":["); low.forEachIndexed { i, v -> if (i > 0) sb.append(','); sb.append(v.toInt()) }; sb.append("]}")
        val r = project.queryText("beats", sb.toString()) as JSONObject
        r.getDouble("bpm").toFloat() to r.getJSONArray("times")
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Chips(content: @Composable () -> Unit) = FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) { content() }

@Composable
private fun Head(t: String, sub: String? = null) = Column(Modifier.padding(top = 6.dp)) {
    Text(t, fontWeight = FontWeight.Bold, fontSize = 14.sp)
    if (sub != null) Text(sub, fontSize = 11.sp, color = Brand.Muted, lineHeight = 15.sp)
}

@Composable
private fun Amount(label: String, v: Float, range: ClosedFloatingPointRange<Float>, show: (Float) -> String, set: (Float) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) {
    Text(label, Modifier.width(74.dp), fontSize = 12.sp); Slider(v, set, Modifier.weight(1f).height(32.dp), valueRange = range); Text(show(v), Modifier.width(64.dp).padding(start = 6.dp), fontSize = 12.sp)
}

@Composable
fun DirectorDialog(st: WorkState, start: Stage = Stage.Move, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var tab by remember { mutableStateOf(start) }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var bad by remember { mutableStateOf(false) }
    // null = بعده يحسب (المشاهد الثقيلة)، حتى ما نكول «ماكو» قبل ما نعرف
    val found by produceState<List<Pair<String, String>>?>(null, st.tick) { value = withContext(Dispatchers.Default) { sceneCharacters(st.project) } }
    val cast = found.orEmpty()
    var picked by remember { mutableStateOf<String?>(null) }
    val who = picked?.takeIf { p -> cast.any { it.first == p } } ?: cast.firstOrNull()?.first
    val fps = st.project.summary.fps
    var secs by remember { mutableFloatStateOf(3f) }
    val from = st.frame; val to = from + (secs * fps).roundToInt()

    // كل أمر: يشتغل بعيد عن الشاشة، والنتيجة أو سبب الرفض ينكتب بالنافذة
    fun go(block: suspend () -> String) { if (busy) return; busy = true; note = null
        scope.launch {
            try { note = block(); bad = false; st.message = note; st.touch() }
            catch (e: CancellationException) { throw e }
            catch (e: Exception) { note = e.message ?: "ما صار"; bad = true }
            finally { busy = false }
        }
    }
    fun cmd(m: String, a: JSONObject, ok: (JSONObject) -> String) = go { val r = withContext(Dispatchers.Default) { st.project.call(m, a) }; ok(r as? JSONObject ?: JSONObject()) }
    fun JSONObject.actor() = apply { if (who != null) put("who", who) }

    Dialog(onDismiss, DialogProperties(dismissOnClickOutside = false, usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        BoxWithConstraints(Modifier.fillMaxSize().tapHidesKeyboard().safeDrawingPadding().imePadding().padding(8.dp), contentAlignment = Alignment.Center) {
            val wide = maxWidth > 560.dp
            Surface(Modifier.widthIn(max = 900.dp).fillMaxSize(), shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, shadowElevation = 12.dp) {
                Column(Modifier.padding(horizontal = 14.dp, vertical = 8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("المخرج", fontWeight = FontWeight.Bold, fontSize = 18.sp)
                        Text(note ?: "يبدي من الإطار ${from + 1}", Modifier.weight(1f).padding(horizontal = 10.dp), fontSize = 12.sp, color = if (note == null) Brand.Muted else if (bad) Brand.RoosterRed else Color(0xFF2E8B57), maxLines = 2, lineHeight = 15.sp)
                        if (busy) CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                        TextButton({ st.project.undo(); st.touch(); note = "رجعت خطوة"; bad = false }, enabled = !busy && st.project.summary.canUndo) { Text("تراجع") }
                        Button(onDismiss) { Text("تم") }
                    }
                    val tabs = @Composable { Stage.entries.forEach { s -> FilterChip(tab == s, { tab = s }, { Text(s.label, fontSize = 12.sp, maxLines = 1) }, leadingIcon = { Icon(s.ic, if (tab == s) Brand.SunnyOrange else Brand.Muted, 16.dp) }) } }
                    val body = @Composable { m: Modifier ->
                        Column(m.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            if (cast.size > 1 && tab !in setOf(Stage.Two, Stage.Talk, Stage.Sound, Stage.Wind)) { Head("الشخصية"); Chips { cast.forEach { (k, v) -> FilterChip(who == k, { picked = k }, { Text(v, fontSize = 12.sp) }) } } }
                            when (tab) {
                                Stage.Move -> {
                                    Amount("المدة", secs, 1f..20f, { "${"%.1f".format(it)} ث" }) { secs = it }
                                    val song = remember(st.tick, st.audioRev) { runCatching { AudioMix.clips(st.project).any { !it.muted } }.getOrDefault(false) }
                                    var useSong by remember { mutableStateOf(true) }
                                    Head("رقص", if (song) "على إيقاع الأغنية الي بالمشروع، أو بإيقاع عادي" else "ضيف أغنية من لوحة الصوت وترقص على إيقاعها")
                                    if (song) FilterChip(useSong, { useSong = !useSong }, { Text("على إيقاع الأغنية", fontSize = 12.sp) })
                                    Chips { remember { st.pairs("dances") }.forEach { (k, n) -> AssistChip({
                                        go {
                                            val a = obj("style" to k, "from" to from, "to" to to).actor(); var bpm = 0f
                                            if (song && useSong) { val (b, t) = st.songBeats(ctx); bpm = b; a.put("bpm", b); a.put("beats", JSONArray((0 until t.length()).map { t.getDouble(it) * fps }.filter { it >= from - fps && it <= to + fps })) }
                                            withContext(Dispatchers.Default) { st.project.call("dance", a) }; "ترقص «$n»" + if (bpm > 0) " على إيقاع ${bpm.roundToInt()} دقة بالدقيقة" else ""
                                        } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }
                                    Head("مشي وركض حسب عدد الأرجل", "يعرف رجلين أو أربع أو أكثر لوحده، والقدم الواگفة ما تزحلق")
                                    var back by remember { mutableStateOf(false) }; var place by remember { mutableStateOf(false) }
                                    Chips { FilterChip(back, { back = !back }, { Text("للجهة الثانية", fontSize = 12.sp) }); FilterChip(place, { place = !place }, { Text("بمكانها", fontSize = 12.sp) }) }
                                    Chips { listOf("walk" to "مشي", "trot" to "خبب", "run" to "ركض", "hop" to "قفز").forEach { (k, n) -> AssistChip({
                                        cmd("gait", obj("kind" to k, "from" to from, "to" to to).actor().apply { if (place) put("distance", 0); if (back) put("direction", -facingOf(st, who)) }) { r -> "$n على ${r.optInt("legs")} أرجل" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }
                                    Head("نقل الحركة لشخصية ثانية", "انسخ من هاي الشخصية، وافتح مشروع ثاني أو اختار شخصية ثانية والصقها. القياسات تتعدل لوحدها")
                                    Chips {
                                        AssistChip({ cmd("motion_copy", obj("from" to 0, "to" to st.project.summary.frames - 1).actor()) { r -> MotionClip.save(ctx, r); "انسخت الحركة" } }, { Text("انسخ حركتها", fontSize = 12.sp) }, enabled = !busy)
                                        AssistChip({ val m = MotionClip.load(ctx); if (m == null) { note = "انسخ حركة أول"; bad = true } else cmd("motion_paste", obj("motion" to m, "from" to from).actor()) { "انلصقت الحركة بقياس هالشخصية" } }, { Text("الصقها هنا", fontSize = 12.sp) }, enabled = !busy)
                                    }
                                }
                                Stage.Kit -> KitTab(st, who, from, secs, { secs = it }, busy, { note = it; bad = true }) { m, a, ok -> cmd(m, a, ok) }
                                Stage.Camera -> {
                                    Head("كاميرا بعمق", "يوزع السما والبعيد والگدام على أعماق، والكاميرا تتحرك بينهم مثل الأفلام. الصورة الواگفة ما تتغير")
                                    AssistChip({ go { val r = withContext(Dispatchers.Default) { st.project.call("auto_depth", obj("frame" to from)) } as JSONArray; val n = (0 until r.length()).count { r.getJSONArray(it).getDouble(1) != 1.0 }; "صار عمق لـ$n طبقة" } }, { Text("سوّي عمق للمشهد", fontSize = 12.sp) }, leadingIcon = { Icon(Ic.Layers, Brand.SunnyOrange, 16.dp) }, enabled = !busy)
                                    Head("لقطات جاهزة")
                                    var power by remember { mutableFloatStateOf(1f) }
                                    Amount("المدة", secs, 0.5f..20f, { "${"%.1f".format(it)} ث" }) { secs = it }
                                    Amount("القوة", power, 0.3f..2f, { "${(it * 100).roundToInt()}٪" }) { power = it }
                                    Chips { remember { st.pairs("camera_moves") }.forEach { (k, n) -> AssistChip({ cmd("camera_shot", obj("kind" to k, "from" to from, "to" to to, "strength" to power).actor()) { "الكاميرا: $n من الإطار ${from + 1} إلى ${to + 1}" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }
                                }
                                Stage.Two -> {
                                    if (found == null) Text("لحظة، أشوف شخصيات المشهد…", fontSize = 13.sp)
                                    else if (cast.size < 2) Text("لازم شخصيتين بالمشهد. من «إضافة» اختار «شخصية من مشروع ثاني».", fontSize = 13.sp)
                                    else {
                                        var a by remember { mutableStateOf(cast[0].first) }; var b by remember { mutableStateOf(cast[1].first) }
                                        Head("الأول"); Chips { cast.forEach { (k, v) -> FilterChip(a == k, { if (b == k) b = a; a = k }, { Text(v, fontSize = 12.sp) }) } }
                                        Head("الثاني"); Chips { cast.forEach { (k, v) -> FilterChip(b == k, { if (a == k) a = b; b = k }, { Text(v, fontSize = 12.sp) }) } }
                                        Head("شيسوون", "الإيد توگف على جسم الثاني وما تعبره")
                                        Chips { listOf("handshake" to "مصافحة", "highfive" to "كفك", "hug" to "حضن", "push" to "دفعة", "pull" to "سحبة").forEach { (k, n) -> AssistChip({ cmd("meet", obj("kind" to k, "a" to a, "b" to b, "from" to from)) { r -> "$n من الإطار ${r.optInt("from") + 1} إلى ${r.optInt("to") + 1}" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }
                                    }
                                }
                                Stage.Talk -> TalkTab(st, cast, busy, { note = it; bad = true }) { go(it) }
                                Stage.Hold -> {
                                    val l = st.layer
                                    var hand by remember { mutableStateOf("") }; var after by remember { mutableStateOf("") }; var keep by remember { mutableStateOf(true) }
                                    Head("خلّي الشخصية تمسك شي", "ارسم الشي أو ضيفه صورة بطبقة لحاله، اختار الطبقة، وارجع هنا")
                                    Text("الطبقة المختارة: ${l?.name ?: "ماكو"}", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                                    Chips { listOf("" to "أقرب إيد", "r" to "اليمين", "l" to "اليسار", "both" to "بالإيدين (صندوق/كوب)").forEach { (k, n) -> FilterChip(hand == k, { hand = k }, { Text(n, fontSize = 12.sp) }) } }
                                    Chips { FilterChip(keep, { keep = true }, { Text("يبقى بإيدها", fontSize = 12.sp) }); listOf("" to "تتركه بمكانه", "drop" to "يوگع", "throw" to "ترميه").forEach { (k, n) -> FilterChip(!keep && after == k, { keep = false; after = k }, { Text(n, fontSize = 12.sp) }) } }
                                    if (!keep) Amount("مدة المسك", secs, 0.5f..20f, { "${"%.1f".format(it)} ث" }) { secs = it }
                                    Button({ cmd("hold", obj("layer" to st.layerId, "hand" to hand, "from" to from, "after" to after).actor().apply { if (!keep) put("to", to) }) { r -> if (r.optBoolean("reach", true)) if (r.optString("hand") == "both") "حملته بالإيدين الثنتين" else "مسكته بالإيد ${if (r.optString("hand") == "r") "اليمين" else "اليسار"}" else "مسكته، بس جان بعيد عن الإيد: قرّبه أكثر" } }, enabled = !busy && l != null) { Text("خلّيها تمسكه") }
                                    Head("جمهور من نفس الشخصية", "كل واحد بلون ملابس وحجم وتوقيت مختلف، والبعيد أصغر")
                                    var n by remember { mutableFloatStateOf(12f) }; var front by remember { mutableStateOf(false) }; var act by remember { mutableStateOf("idle") }
                                    Amount("العدد", n, 2f..40f, { "${it.roundToInt()}" }) { n = it }
                                    Chips { listOf("idle" to "واگفين يتنفسون", "groove" to "يرگصون", "hype" to "متحمسين", "" to "نفس حركتها").forEach { (k, v) -> FilterChip(act == k, { act = k }, { Text(v, fontSize = 12.sp) }) }; FilterChip(front, { front = !front }, { Text("گدام الشخصيات", fontSize = 12.sp) }) }
                                    Button({ cmd("crowd", obj("count" to n.roundToInt(), "act" to act, "front" to front).actor()) { r -> val k = r.optInt("count"); "صار جمهور $k" + if (k < n.roundToInt()) " (هالشخصية ثقيلة، فخليته أقل حتى يبقى سلس)" else "" } }, enabled = !busy) { Text("سوّي جمهور") }
                                }
                                Stage.Wear -> WearTab(st, who, busy) { m, a, ok -> cmd(m, a.actor(), ok) }
                                Stage.Sound -> {
                                    val sounds = remember { st.ask("sounds").objs() }
                                    Head("صوت الخطوات التلقائي", "يلگى لحظة لمس كل قدم للأرض ويحط الصوت بوقته بالضبط")
                                    if (cast.size > 1) Chips { cast.forEach { (k, v) -> FilterChip(who == k, { picked = k }, { Text(v, fontSize = 12.sp) }) } }
                                    Chips { sounds.filter { it.getString("group") == "خطوات" }.forEach { s -> AssistChip({ cmd("add_steps", obj("surface" to s.getString("id")).actor()) { r -> st.audioRev++; "انحطت ${r.optInt("steps")} خطوة بوقتها" } }, { Text(s.getString("name").removePrefix("خطوة "), fontSize = 12.sp) }, enabled = !busy) } }
                                    Text("الصوت ينحط على الإطار ${from + 1}. كلها مصنوعة داخل ريشة: حرة حتى للتجارة.", fontSize = 11.sp, color = Brand.Muted)
                                    sounds.map { it.getString("group") }.distinct().forEach { g -> Head(g); Chips { sounds.filter { it.getString("group") == g }.forEach { s -> AssistChip({ go { withContext(Dispatchers.Default) { st.project.call("add_sound", obj("sound" to s.getString("id"), "start" to from)) }; st.audioRev++; "انضاف «${s.getString("name")}»" } }, { Text(s.getString("name"), fontSize = 12.sp) }, enabled = !busy) } } }
                                }
                                Stage.Wind -> WindTab(st, busy) { m, a, ok -> cmd(m, a, ok) }
                            }
                            Spacer(Modifier.height(10.dp))
                        }
                    }
                    if (wide) Row(Modifier.weight(1f)) { Column(Modifier.width(168.dp).verticalScroll(rememberScrollState())) { tabs() }; Spacer(Modifier.width(12.dp)); body(Modifier.weight(1f)) }
                    else { Chips { tabs() }; body(Modifier.weight(1f)) }
                }
            }
        }
    }
}

/** اتجاه وجه الشخصية (1 يمين، -1 يسار) حتى «الجهة الثانية» تكون عكسه. */
private fun facingOf(st: WorkState, who: String?): Int = runCatching { (st.project.query("facing", obj("who" to (who ?: ""))) as Number).toInt() }.getOrDefault(1).let { if (it < 0) -1 else 1 }

@Composable
private fun TalkTab(st: WorkState, cast: List<Pair<String, String>>, busy: Boolean, fail: (String) -> Unit, go: (suspend () -> String) -> Unit) {
    val ctx = LocalContext.current
    val people = cast.ifEmpty { listOf("" to "الشخصية") }
    var lines by remember { mutableStateOf(listOf(TalkLine(people[0].first, ""), TalkLine(people.getOrElse(1) { people[0] }.first, ""))) }
    var cam by remember { mutableStateOf("cuts") }; var subs by remember { mutableStateOf(true) }; var voice by remember { mutableStateOf(true) }
    Head("اكتب الحوار", "كل جملة: الفم يحچي، الثاني يسمع ويهز راسه، والكاميرا تروح للي يحچي")
    lines.forEachIndexed { i, l ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (cast.size > 1) { val k = people.indexOfFirst { it.first == l.who }.coerceAtLeast(0); AssistChip({ lines = lines.toMutableList().also { it[i] = l.copy(who = people[(k + 1) % people.size].first) } }, { Text(people[k].second.substringBefore(" ("), fontSize = 12.sp, maxLines = 1) }, Modifier.widthIn(max = 130.dp)) }
            OutlinedTextField(l.text, { t -> lines = lines.toMutableList().also { it[i] = l.copy(text = t) } }, Modifier.weight(1f), placeholder = { Text("الجملة ${i + 1}", fontSize = 12.sp) }, maxLines = 2)
            if (lines.size > 1) ToolButton(Ic.Trash, "حذف الجملة", tint = Brand.RoosterRed) { lines = lines.filterIndexed { j, _ -> j != i } }
        }
    }
    TextButton({ val last = people.indexOfFirst { it.first == lines.last().who }; lines = lines + TalkLine(people[(last + 1) % people.size].first, "") }) { Text("+ جملة") }
    Chips { listOf("cuts" to "الكاميرا تقطع", "smooth" to "الكاميرا تتحرك بنعومة", "wide" to "بدون كاميرا").forEach { (k, n) -> FilterChip(cam == k, { cam = k }, { Text(n, fontSize = 12.sp) }) } }
    Chips { FilterChip(voice, { voice = !voice }, { Text("بصوت الجهاز", fontSize = 12.sp) }); FilterChip(subs, { subs = !subs }, { Text("ترجمة كلمة كلمة", fontSize = 12.sp) }) }
    val ready = lines.filter { it.text.isNotBlank() }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ go { st.directTalk(ctx, ready, cam, subs, if (voice) listOf(Voice.Tone.Normal) + Voice.Tone.entries.filter { it != Voice.Tone.Normal } else null) } }, enabled = !busy && ready.isNotEmpty()) { Text(if (busy) "لحظة…" else "سوّي الحوار") }
        OutlinedButton({
            val fps = st.project.summary.fps; var f = st.frame.toFloat()
            // ترجمة بس: كل جملة بوقت قرايتها
            val a = JSONArray(ready.map { l -> val n = (l.text.split(' ').count { it.isNotBlank() } * 0.42f + 0.4f) * fps; obj("text" to l.text, "from" to f, "to" to f + n).also { f += n + 2 } })
            go { withContext(Dispatchers.Default) { st.project.call("subtitles", obj("lines" to a)) }; "انحطت الترجمة، كل كلمة تتلون بوقتها" }
        }, enabled = !busy && ready.isNotEmpty()) { Text("ترجمة بس") }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WearTab(st: WorkState, who: String?, busy: Boolean, cmd: (String, JSONObject, (JSONObject) -> String) -> Unit) {
    val arg = { JSONObject().apply { if (who != null) put("who", who) } }
    val known by produceState<List<Int>?>(null, st.tick, who) { value = withContext(Dispatchers.Default) { runCatching { (st.project.query("palette", arg()) as JSONArray).objs().map { it.getLong("color").toInt() } }.getOrDefault(emptyList()) } }
    val colors = known.orEmpty()
    val fits = remember(st.tick, busy) { st.ask("outfits").objs() }
    var from by remember(colors) { mutableStateOf<Int?>(null) }
    val dot = @Composable { c: Int, on: Boolean, tap: () -> Unit -> Box(Modifier.padding(3.dp).size(38.dp).clip(CircleShape).background(Color(c)).border(if (on) 3.dp else 1.dp, if (on) Brand.SunnyOrange else Brand.Muted, CircleShape).clickable(enabled = !busy, onClick = tap)) }
    Head("ألوان الشخصية", "اختار لون من الشخصية، وبعدها اللون الجديد. الظل والإضاءة يتبدلون وياه")
    FlowRow { colors.forEach { c -> dot(c, from == c) { from = if (from == c) null else c } } }
    if (known == null) Text("لحظة…", fontSize = 12.sp) else if (colors.isEmpty()) Text("هالشخصية مصنوعة من صور مو من أشكال، فتبديل الألوان ما يشتغل عليها.", fontSize = 12.sp)
    from?.let { f ->
        Text("بدّله إلى:", fontSize = 12.sp)
        FlowRow { (listOf(st.color) + SWATCH).forEach { c -> dot(c, false) { cmd("swap_color", obj("from" to (f.toLong() and 0xFFFFFFFFL), "to" to (c.toLong() and 0xFFFFFFFFL))) { r -> "تبدل اللون بـ${r.optInt("shapes")} شكل" } } } }
        Text("أول لون هو لون الفرشة الحالي، فأي لون تختاره من لوحة الألوان يطلع هنا.", fontSize = 11.sp, color = Brand.Muted)
    }
    Head("الأطقم", "احفظ شكلها هسه (الألوان والطبقات الظاهرة)، والبسه بأي وقت. حتى تسوي قميص ثاني: ارسمه بطبقة، واخفي القديم، واحفظ طقم")
    AssistChip({ cmd("outfit_save", JSONObject()) { "انحفظ الطقم" } }, { Text("احفظ الطقم الحالي", fontSize = 12.sp) }, enabled = !busy && colors.isNotEmpty())
    fits.forEachIndexed { i, o ->
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(o.optString("name"), Modifier.width(80.dp), fontSize = 13.sp)
            o.optJSONArray("colors")?.let { a -> (0 until a.length()).forEach { Box(Modifier.padding(2.dp).size(18.dp).clip(CircleShape).background(Color(a.getLong(it).toInt()))) } }
            Spacer(Modifier.weight(1f))
            TextButton({ cmd("outfit_wear", obj("index" to i)) { "لبست «${o.optString("name")}»" } }, enabled = !busy) { Text("البسه") }
            ToolButton(Ic.Trash, "حذف الطقم", tint = Brand.RoosterRed) { cmd("outfit_delete", obj("index" to i)) { "انحذف الطقم" } }
        }
    }
}

private val SWATCH = listOf(0xFFE53935, 0xFFFB8C00, 0xFFFDD835, 0xFF43A047, 0xFF00897B, 0xFF1E88E5, 0xFF3949AB, 0xFF8E24AA, 0xFFD81B60, 0xFF6D4C41, 0xFFF5F0E6, 0xFF9E9E9E, 0xFF37474F, 0xFF1B1B1F).map { it.toInt() }

@Composable
private fun WindTab(st: WorkState, busy: Boolean, cmd: (String, JSONObject, (JSONObject) -> String) -> Unit) {
    val fx = remember(st.tick) { runCatching { st.fxState().first }.getOrDefault(JSONArray()) }
    val at = (0 until fx.length()).firstOrNull { fx.getJSONObject(it).optString("type") == "wind" }
    val w = at?.let { fx.getJSONObject(it) }
    var force by remember(w?.toString()) { mutableFloatStateOf(w?.optDouble("force", 1.0)?.toFloat() ?: 1f) }
    var gust by remember(w?.toString()) { mutableFloatStateOf(w?.optDouble("gust", 0.6)?.toFloat() ?: 0.6f) }
    // الاتجاه بالدرجات: ٠ يمين، ٩٠ جوّه، ١٨٠ يسار، ٢٧٠ فوق
    var deg by remember(w?.toString()) { mutableFloatStateOf(((Math.toDegrees(w?.optDouble("angle", 0.0) ?: 0.0) % 360 + 360) % 360).toFloat()) }
    fun put() {
        val (l, c) = st.fxState(); val out = JSONArray(l.objs().filter { it.optString("type") != "wind" })
        out.put(obj("type" to "wind", "angle" to Math.toRadians(deg.toDouble()), "force" to force, "gust" to gust)); st.setFx(out, c, "الهوا يهب على المشهد كله")
    }
    Head("هوا المشهد", "يهب على كل المشهد مثل موجة: الشعر، الملابس، الأشجار، المطر والدخان")
    Chips { listOf(0f to "لليمين", 180f to "لليسار", 270f to "لفوق", 90f to "لجوّه").forEach { (a, n) -> FilterChip(kotlin.math.abs(deg - a) < 1f, { deg = a; if (w != null) put() }, { Text(n, fontSize = 12.sp) }) } }
    Amount("الاتجاه", deg, 0f..359f, { "${it.roundToInt()}°" }) { deg = it }
    Amount("القوة", force, 0.1f..3f, { "${(it * 100).roundToInt()}٪" }) { force = it }
    Amount("الاضطراب", gust, 0f..1f, { "${(it * 100).roundToInt()}٪" }) { gust = it }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ put() }, enabled = !busy) { Text(if (w == null) "شغّل الهوا" else "حدّث الهوا") }
        if (w != null) OutlinedButton({ val (l, c) = st.fxState(); st.setFx(JSONArray(l.objs().filter { it.optString("type") != "wind" }), c, "انطفى الهوا") }) { Text("اطفيه") }
    }
    Head("خلّي شعر وملابس الشخصية تحس بالهوا", "نوابض للشعر والملابس والذيل، والملابس تصطدم بالرجل وما تعبرها")
    AssistChip({ cmd("auto_physics", JSONObject()) { r -> val n = r.optInt("added"); if (n > 0) "انضافت فيزياء لـ$n عظمة" else "ما لگيت عظام شعر أو ملابس أو ذيل جديدة" } }, { Text("فيزياء تلقائية", fontSize = 12.sp) }, enabled = !busy)
    Head("خلّي الرسمة نفسها تتمايل", "شجرة، علم، ستارة، زرع: اختار طبقتها، ومن وين مثبتة")
    Text("الطبقة المختارة: ${st.layer?.name ?: "ماكو"}", fontSize = 12.sp, fontWeight = FontWeight.Bold)
    Chips { listOf("bottom" to "من جوه (شجرة)", "top" to "من فوگ (ستارة)", "left" to "من اليسار (علم)", "right" to "من اليمين (علم)").forEach { (k, n) -> AssistChip({ cmd("wind_sway", obj("layer" to st.layerId, "hold" to k)) { "صارت تتمايل بالهوا" + if (w == null) ". شغّل هوا المشهد حتى تتحرك" else "" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }
}

/** مكتبة الحركات المحفوظة باسم: تبقى بكل المشاريع. */
object MotionShelf {
    private fun file(c: Context) = File(c.filesDir, "motion_shelf.json")
    fun list(c: Context): List<JSONObject> = runCatching { JSONArray(file(c).readText()).objs() }.getOrDefault(emptyList())
    private fun write(c: Context, v: List<JSONObject>) = file(c).writeText(JSONArray(v).toString())
    fun add(c: Context, name: String, motion: Any) = write(c, list(c) + obj("name" to name, "motion" to motion))
    fun remove(c: Context, at: Int) = write(c, list(c).filterIndexed { i, _ -> i != at })
}

/** أساليب المشي، مكتبة الحركة، أشكال الإيد، القعدة، تصادم الإيد، دمج الحركات، والوجه الجاهز. */
@Composable
private fun KitTab(st: WorkState, who: String?, from: Int, secs: Float, setSecs: (Float) -> Unit, busy: Boolean, fail: (String) -> Unit, cmd: (String, JSONObject, (JSONObject) -> String) -> Unit) {
    val ctx = LocalContext.current
    val last = st.project.summary.frames - 1
    fun args(vararg p: Pair<String, Any>) = obj(*p).apply { if (who != null) put("who", who) }
    Amount("المدة", secs, 0.5f..20f, { "${"%.1f".format(it)} ث" }, setSecs)

    Head("أسلوب المشي والحركة", "سوّي مشي أو ركض من «حركة ورقص» أول، وبعدين اختار أسلوبه")
    Chips { remember { st.ask("walk_styles").objs() }.forEach { s -> val n = s.getString("name")
        AssistChip({ cmd("walk_style", args("style" to s.getString("id"), "from" to 0, "to" to last)) { "صار الأسلوب «$n»" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }

    Head("مكتبة الحركات", "احفظ حركة هالشخصية باسم، ولبّسها أي شخصية بأي مشروع")
    var shelf by remember { mutableStateOf(MotionShelf.list(ctx)) }
    var name by remember { mutableStateOf("") }
    OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text("اسم الحركة", fontSize = 12.sp) })
    Chips { AssistChip({ val label = name.trim()
        runCatching { st.project.call("motion_copy", args("from" to 0, "to" to last)) }
            .onSuccess { m -> MotionShelf.add(ctx, label.ifEmpty { "حركة ${shelf.size + 1}" }, m as Any); shelf = MotionShelf.list(ctx); name = "" }
            .onFailure { fail(it.message ?: "ما صار") }
    }, { Text("احفظ الحركة", fontSize = 12.sp) }, enabled = !busy) }
    Chips { shelf.forEachIndexed { i, m -> val n = m.getString("name")
        InputChip(false, { cmd("motion_paste", args("motion" to m.getJSONObject("motion"), "from" to from)) { "انلصقت «$n»" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy,
            trailingIcon = { Box(Modifier.clickable { MotionShelf.remove(ctx, i); shelf = MotionShelf.list(ctx) }) { Icon(Ic.Trash, Brand.Muted, 14.dp) } }) } }

    Head("شكل الإيد", "يحتاج عظام أصابع: اختار الساعد وأضف «قالب الإيد» مرة وحدة")
    var side by remember { mutableStateOf("both") }
    Chips { listOf("both" to "الثنتين", "r" to "اليمين", "l" to "اليسار").forEach { (k, n) -> FilterChip(side == k, { side = k }, { Text(n, fontSize = 12.sp) }) } }
    Chips { remember { st.ask("hand_shapes").objs() }.forEach { s -> val n = s.getString("name")
        AssistChip({ cmd("hand_shape", args("shape" to s.getString("id"), "side" to side, "from" to from)) { "الإيد: $n" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }

    Head("قعدة ووقوف", "القدمين تبقى بمكانها")
    var chair by remember { mutableStateOf(true) }
    var flip by remember { mutableStateOf(false) }
    Chips { FilterChip(chair, { chair = !chair }, { Text("ارسم كرسي", fontSize = 12.sp) }); FilterChip(flip, { flip = !flip }, { Text("للجهة الثانية", fontSize = 12.sp) }) }
    Chips { remember { st.ask("stances").objs() }.forEach { s -> val n = s.getString("name")
        AssistChip({ cmd("stance", args("kind" to s.getString("id"), "from" to from, "seconds" to secs.toDouble(), "chair" to chair).apply { if (flip) put("face", -facingOf(st, who)) }) { "صار: $n" } }, { Text(n, fontSize = 12.sp) }, enabled = !busy) } }

    Head("ترتيب الحركة")
    Chips {
        AssistChip({ cmd("collide", args("from" to from, "to" to minOf(last, from + (secs * st.project.summary.fps).roundToInt()))) { r -> "انفحص ${r.optInt("frames")} إطار، وانصلحت الإيد بـ${r.optInt("fixed")} مكان" } }, { Text("لا تدخل الإيد بالجسم", fontSize = 12.sp) }, enabled = !busy)
        AssistChip({ cmd("blend_motion", args("at" to from)) { "اندمجت الحركتين عند الإطار ${from + 1}" } }, { Text("نعّم الانتقال هنا", fontSize = 12.sp) }, enabled = !busy)
    }

    Head("وجه جاهز", "يضيف ٩ أشكال فم وعيون ترمش لشخصية ما بيها، ويشتغل ويا مزامنة الشفاه")
    Chips {
        AssistChip({ cmd("face_set", args("frame" to from, "mouth" to true, "eyes" to false)) { "انضافت الأفواه" } }, { Text("أضف أفواه", fontSize = 12.sp) }, enabled = !busy)
        AssistChip({ cmd("face_set", args("frame" to from, "mouth" to false, "eyes" to true)) { "انضافت العيون" } }, { Text("أضف عيون", fontSize = 12.sp) }, enabled = !busy)
    }
}
