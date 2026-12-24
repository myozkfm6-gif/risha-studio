package com.risha.studio.agents

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.Project
import com.risha.studio.home.ProjectEntry
import com.risha.studio.home.ProjectStore
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Ic
import com.risha.studio.ui.Icon
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** لون وأيقونة كل وكيل بالغرفة. */
private val AGENT_STYLE = mapOf(
    "director" to (Brand.VividPurple to Ic.Film),
    "rigger" to (Brand.SkyBlue to Ic.Bone),
    "animator" to (Brand.SunnyOrange to Ic.MotionPath),
    "critic" to (Brand.RoosterRed to Ic.Eye),
    // من طريقة سرب JCode: منسّق يقسم الشغل، عمّال يشتغلون سوا، ومراجع يقيس
    "coordinator" to (Brand.DeepPurple to Ic.Tree),
    "workers" to (Brand.SkyBlue to Ic.Character),
    "reviewer" to (Brand.Charcoal to Ic.Check),
    "analyst" to (Brand.DeepPurple to Ic.Eye),
    "planner" to (Brand.VividPurple to Ic.Tree),
    "physics" to (Brand.SkyBlue to Ic.Spark),
    "corrector" to (Brand.SunnyOrange to Ic.Check),
    "you" to (Brand.DeepPurple to Ic.Character),
)

/** حالة الغرفة (منفصلة حتى تنفحص وتنرسم بالاختبارات). */
class RoomState {
    var lines by mutableStateOf(listOf<AgentsClient.Line>())
    var busy by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    var result by mutableStateOf<Project?>(null)
    /** تحليل الشخصية المحلي (بمحرك ريشة على الجهاز، أول ما تختار المشروع) */
    var analysis by mutableStateOf<Analysis?>(null)
    var stage by mutableStateOf("")
    var plan by mutableStateOf(listOf<String>())
    var checks by mutableStateOf(listOf<AgentsClient.TaskCheck>())
    var paused by mutableStateOf(false)
    var jobId by mutableStateOf<String?>(null)
    /** النتيجة تنتظر موافقتك: ما تنحفظ إلا تضغط «اعتماد» */
    var pending by mutableStateOf<ByteArray?>(null)
    var previews by mutableStateOf(listOf<androidx.compose.ui.graphics.ImageBitmap>())
}

/** ملخص تحليل الشخصية: الي يعرضه التطبيق قبل ما ترسل الطلب. */
data class Analysis(
    val kind: String, val bones: Int, val usable: Int, val layers: Int, val bound: Int, val parts: String,
    val ready: Boolean, val needsRig: Boolean, val threeQuarter: Boolean, val turn: List<String>, val ik: Int, val warnings: List<String>,
) {
    companion object {
        private val KINDS = mapOf("biped" to "شخصية على رجلين", "quadruped" to "حيوان على أربع", "bird" to "طير", "creature" to "مخلوق", "object" to "جسم")

        fun of(p: org.json.JSONObject): Analysis {
            val ch = p.optJSONArray("characters")?.optJSONObject(0) ?: org.json.JSONObject()
            val parts = ch.optJSONObject("parts") ?: org.json.JSONObject()
            val names = mutableListOf<String>()
            listOf("head" to "راس", "neck" to "رقبة", "spine" to "عمود", "pelvis" to "حوض").forEach { (k, n) -> if (parts.optBoolean(k)) names += n }
            listOf("arms" to "ذراع", "legs" to "رجل", "wings" to "جناح", "tail" to "ذيل", "ears" to "أذن", "hair" to "شعر").forEach { (k, n) ->
                val c = parts.optInt(k); if (c > 0) names += "$c $n"
            }
            val turn = p.optJSONArray("turn_controls")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()
            val warn = mutableListOf<String>()
            val iss = p.optJSONArray("issues")
            if (iss != null && iss.length() > 0) warn += "${iss.length()} عظمة ما تحرك رسم (مساعدة أو أهداف)"
            if (p.optBoolean("needs_rig")) warn += "ماكو هيكل صالح؛ الفريق يبني هيكل تلقائي"
            if (parts.optInt("legs") == 0) warn += "ما بانت رجلين: المشي يكون انتقال بدون خطوات"
            return Analysis(KINDS[ch.optString("kind")] ?: "شخصية", p.optInt("bone_count"), p.optInt("usable_bones"), p.optInt("layers"), p.optInt("bound_layers"),
                names.joinToString("، "), p.optBoolean("ready"), p.optBoolean("needs_rig"), p.optBoolean("three_quarter"), turn, p.optInt("ik_chains"), warn)
        }

        /** يفتح المشروع محلياً ويحلله بالمحرك (بدون نت وبدون ما يغير الملف). */
        fun analyze(file: java.io.File): Analysis? = runCatching {
            val (pr, _) = Project.open(file)
            try { (pr.query("character_profile", org.json.JSONObject()) as? org.json.JSONObject)?.let { of(it) } } finally { pr.close() }
        }.getOrNull()
    }
}

/** معاينة: بداية ونص ونهاية الحركة، مرسومة بمحرك ريشة. */
fun previewFrames(bytes: ByteArray): List<androidx.compose.ui.graphics.ImageBitmap> = runCatching {
    val (pr, _) = Project.openBytes(bytes, null)
    try {
        val n = pr.summary.frames
        listOf(0f, n / 2f, (n - 1).toFloat()).map { f ->
            val b = com.risha.studio.engine.Renderer().renderFrame(pr, f, 240f / pr.summary.width.coerceAtLeast(1))
            b.asImageBitmap()
        }
    } finally { pr.close() }
}.getOrDefault(emptyList())

private val STAGES = listOf("analyze" to "تحليل", "plan" to "تخطيط", "rig" to "العظام", "animate" to "تحريك", "verify" to "فحص", "correct" to "تصحيح")

/** غرفة الوكلاء: تختار مشروع، تكتب طلبك، والفريق على السيرفر (المخرج، خبير العظام، المحرّك، الناقد) يشتغل عليه قدامك. */
@Composable
fun AgentsRoom(store: ProjectStore, onOpen: (Project) -> Unit, onClose: () -> Unit) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val client = remember { AgentsClient(ctx) }
    var paired by remember { mutableStateOf(client.paired) }
    val st = remember { RoomState() }
    val scope = rememberCoroutineScope()
    val projects = remember { store.list() }
    var pick by remember { mutableStateOf(projects.firstOrNull()) }
    var pairText by remember { mutableStateOf("") }
    LaunchedEffect(pick?.file) {
        st.analysis = null
        pick?.file?.let { f -> st.analysis = withContext(Dispatchers.IO) { Analysis.analyze(f) } }
    }
    suspend fun follow(id: String, base: ProjectEntry?) {
        st.jobId = id; st.busy = true
        try {
            var job: AgentsClient.Job
            while (true) {
                job = withContext(Dispatchers.IO) { client.job(id) }
                st.lines = st.lines.take(1).filter { it.agent == "you" } + job.lines
                st.stage = job.stage; st.plan = job.plan; st.checks = job.checks; st.paused = job.paused
                if (job.status != "running") break
                delay(900)
            }
            if (job.status == "done") {
                val bytes = withContext(Dispatchers.IO) { client.result(id) }
                st.pending = bytes
                st.previews = withContext(Dispatchers.Default) { previewFrames(bytes) }
            } else st.error = job.error.ifBlank { "الفريق ما كمل" }
            client.lastJob = null
        } catch (e: AgentsClient.AgentsError) {
            st.error = e.message; paired = client.paired
        } finally { st.busy = false; st.jobId = null }
    }
    // إذا التطبيق انسد أثناء الشغل: نرجع نتابع نفس المهمة
    LaunchedEffect(Unit) {
        client.lastJob?.let { (id, file) -> if (client.paired) { pick = projects.firstOrNull { it.file.path == file } ?: pick; follow(id, pick) } }
    }
    androidx.compose.ui.window.Dialog(onClose, androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        AgentsRoomContent(paired, pairText, { pairText = it },
            onPair = {
                st.busy = true; st.error = null
                scope.launch {
                    val e = withContext(Dispatchers.IO) { runCatching { client.pair(pairText) }.exceptionOrNull() }
                    st.busy = false
                    if (e == null) { paired = true; pairText = "" } else st.error = e.message
                }
            },
            onUnpair = { client.unpair(); paired = false },
            projects, pick, { pick = it }, st,
            onSend = { req ->
                val p = pick ?: return@AgentsRoomContent
                st.busy = true; st.error = null; st.result = null; st.pending = null; st.previews = emptyList()
                st.plan = emptyList(); st.checks = emptyList(); st.stage = ""
                st.lines = listOf(AgentsClient.Line("you", "إنت", "مشروع رقم ${p.number} «${p.name}»: $req"))
                scope.launch {
                    try {
                        val id = withContext(Dispatchers.IO) { client.submit(p.file, req) }
                        client.lastJob = id to p.file.path
                        follow(id, p)
                    } catch (e: AgentsClient.AgentsError) {
                        st.error = e.message; paired = client.paired; st.busy = false
                    }
                }
            },
            onControl = { action ->
                val id = st.jobId ?: return@AgentsRoomContent
                scope.launch {
                    val e = withContext(Dispatchers.IO) { runCatching { client.control(id, action) }.exceptionOrNull() }
                    if (e != null) st.error = e.message else if (action != "cancel") st.paused = action == "pause"
                }
            },
            onApprove = { ok ->
                val bytes = st.pending
                val p = pick
                st.pending = null; st.previews = emptyList()
                if (ok && bytes != null && p != null) scope.launch {
                    st.result = withContext(Dispatchers.IO) { store.import(bytes, "${p.name} (الوكلاء)").first }
                }
            },
            onOpenResult = { st.result?.let { r -> st.result = null; onOpen(r) } },
            onClose = onClose)
    }
}

@Composable
fun AgentsRoomContent(
    paired: Boolean, pairText: String, setPairText: (String) -> Unit, onPair: () -> Unit, onUnpair: () -> Unit,
    projects: List<ProjectEntry>, pick: ProjectEntry?, setPick: (ProjectEntry) -> Unit, st: RoomState,
    onSend: (String) -> Unit, onOpenResult: () -> Unit, onClose: () -> Unit,
    onControl: (String) -> Unit = {}, onApprove: (Boolean) -> Unit = {},
) {
    var req by remember { mutableStateOf("") }
    val list = rememberLazyListState()
    LaunchedEffect(st.lines.size) { if (st.lines.isNotEmpty()) list.animateScrollToItem(st.lines.size - 1) }
    Column(Modifier.fillMaxSize().background(Brand.bgGradient).padding(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Spark, Brand.SunnyOrange, 24.dp); Spacer(Modifier.width(8.dp))
            Column(Modifier.weight(1f)) {
                Text("غرفة الوكلاء", fontWeight = FontWeight.ExtraBold, fontSize = 20.sp, color = Brand.DeepPurple)
                Text("محلل الشخصية • المخطط • خبير العظام • المحرّك • الفيزياء • الناقد • المصحّح — بمحرك ريشة", fontSize = 11.sp, color = Brand.Muted)
            }
            Box(Modifier.size(36.dp).clip(CircleShape).clickable { onClose() }, contentAlignment = Alignment.Center) { Icon(Ic.Close, Brand.Muted, 20.dp) }
        }
        Spacer(Modifier.height(10.dp))
        if (!paired) {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Brand.Surface).padding(14.dp)) {
                Text("ربط التطبيق بالفريق", fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                Text("١. ببوت ريشة بتيليجرام اكتب ‎/app‎\n٢. انسخ الرمز الي يبدي بـ risha-pair والصقه هنا.\nالتطبيق ما يحمل أي مفتاح؛ الفريق ونماذجه على سيرفرك.", fontSize = 12.sp, color = Brand.Charcoal)
                OutlinedTextField(pairText, setPairText, Modifier.fillMaxWidth().padding(top = 8.dp), placeholder = { Text("risha-pair:…", fontSize = 12.sp) }, maxLines = 3)
                TextButton(onPair, enabled = !st.busy && pairText.isNotBlank()) { Text(if (st.busy) "دا أربط…" else "ربط") }
                st.error?.let { Text(it, color = Brand.RoosterRed, fontSize = 12.sp) }
            }
            return@Column
        }
        Text("المشروع", fontSize = 12.sp, color = Brand.Muted)
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 6.dp)) {
            if (projects.isEmpty()) Text("ماكو مشاريع بعد؛ افتح مثال أو سوّي مشروع.", fontSize = 12.sp, color = Brand.Muted)
            projects.forEach { e ->
                val on = e.file == pick?.file
                Box(Modifier.padding(end = 6.dp).clip(RoundedCornerShape(14.dp)).background(if (on) Brand.VividPurple else Color.White)
                    .clickable(enabled = !st.busy) { setPick(e) }.padding(horizontal = 12.dp, vertical = 8.dp)) {
                    Text("${e.number}. ${e.name}", color = if (on) Color.White else Brand.Charcoal, fontSize = 13.sp, maxLines = 1)
                }
            }
        }
        st.analysis?.let { AnalysisCard(it) }
        if (st.busy || st.plan.isNotEmpty()) StageBar(st, onControl)
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = list, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (st.plan.isNotEmpty()) item { PlanCard(st.plan) }
            if (st.lines.isEmpty()) item {
                Text("اكتب للفريق شنو تريد، مثلاً: «خلي الشخصية تمشي من بداية اللوحة لنهايتها 6 ثواني وبعدين تلوّح».\nالنتيجة تنحفظ كمشروع جديد، والأصلي يبقى مثل ما هو.",
                    fontSize = 13.sp, color = Brand.Muted, modifier = Modifier.padding(8.dp))
            }
            items(st.lines) { l -> AgentBubble(l) }
            if (st.checks.isNotEmpty()) item { ChecksCard(st.checks) }
            if (st.busy) item { Text(if (st.paused) "الفريق موقوف مؤقتاً…" else "الفريق دا يشتغل…", fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.padding(8.dp)) }
        }
        if (st.pending != null) ApproveCard(st, onApprove)
        st.error?.let { Text("⚠ $it", color = Brand.RoosterRed, fontSize = 12.sp) }
        st.result?.let {
            Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Color(0xFFE9F8EE)).clickable { onOpenResult() }.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.Check, Color(0xFF2E9E5B), 20.dp); Spacer(Modifier.width(8.dp))
                Text("انحفظ مشروع جديد «${it.summary.name}» — افتحه", color = Color(0xFF1E6B3D), fontWeight = FontWeight.Bold, fontSize = 13.sp)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
            OutlinedTextField(req, { req = it }, Modifier.weight(1f), placeholder = { Text("طلبك للفريق…", fontSize = 13.sp) }, maxLines = 3)
            Spacer(Modifier.width(6.dp))
            Box(Modifier.size(48.dp).clip(CircleShape).background(if (st.busy || pick == null) Brand.Muted else Brand.SunnyOrange)
                .clickable(enabled = !st.busy && pick != null && req.isNotBlank()) { onSend(req.trim()); req = "" }, contentAlignment = Alignment.Center) {
                Icon(Ic.Arrow, Color.White, 22.dp)
            }
        }
        TextButton(onUnpair, enabled = !st.busy) { Text("فك الربط", fontSize = 11.sp, color = Brand.Muted) }
    }
}

@Composable
private fun AgentBubble(l: AgentsClient.Line) {
    val (color, ic) = AGENT_STYLE[l.agent] ?: (Brand.Muted to Ic.Spark)
    val me = l.agent == "you"
    Row(Modifier.fillMaxWidth(), horizontalArrangement = if (me) Arrangement.End else Arrangement.Start, verticalAlignment = Alignment.Top) {
        if (!me) {
            Box(Modifier.size(34.dp).clip(CircleShape).background(color), contentAlignment = Alignment.Center) { Icon(ic, Color.White, 18.dp) }
            Spacer(Modifier.width(6.dp))
        }
        Column(Modifier.widthIn(max = 300.dp).clip(RoundedCornerShape(16.dp)).background(if (me) Brand.SoftPeach else Color.White).padding(10.dp)) {
            Text(l.name, color = color, fontWeight = FontWeight.Bold, fontSize = 12.sp)
            Text(l.text, color = Brand.Charcoal, fontSize = 13.sp)
        }
    }
}


@Composable
private fun Chip(text: String, color: Color) {
    Box(Modifier.padding(end = 4.dp, bottom = 4.dp).clip(RoundedCornerShape(10.dp)).background(color.copy(alpha = 0.14f)).padding(horizontal = 8.dp, vertical = 3.dp)) {
        Text(text, color = color, fontSize = 11.sp, fontWeight = FontWeight.Bold)
    }
}

/** بطاقة تحليل الشخصية: النوع، العظام والطبقات، الأجزاء، الجاهزية والتحذيرات. */
@Composable
fun AnalysisCard(a: Analysis) {
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(16.dp)).background(Brand.Surface).padding(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Eye, Brand.DeepPurple, 16.dp); Spacer(Modifier.width(6.dp))
            Text("تحليل الشخصية: ${a.kind}", fontWeight = FontWeight.Bold, color = Brand.DeepPurple, fontSize = 13.sp, modifier = Modifier.weight(1f))
            Chip(if (a.ready) "جاهزة للتحريك" else "تحتاج هيكل", if (a.ready) Color(0xFF2E9E5B) else Brand.RoosterRed)
        }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 6.dp)) {
            Chip("${a.bones} عظمة (${a.usable} صالحة)", Brand.SkyBlue)
            Chip("${a.layers} طبقة (${a.bound} مربوطة)", Brand.VividPurple)
            if (a.ik > 0) Chip("${a.ik} سلسلة IK", Brand.SunnyOrange)
            Chip(if (a.threeQuarter) "عندها ثلاثة أرباع" else "بدون منظر ثلاثة أرباع", Brand.Charcoal)
            if (a.turn.isNotEmpty()) Chip("التفاف: ${a.turn.joinToString("، ")}", Brand.Charcoal)
        }
        if (a.parts.isNotBlank()) Text("الأجزاء: ${a.parts}", fontSize = 11.sp, color = Brand.Charcoal)
        a.warnings.forEach { Text("⚠ $it", fontSize = 11.sp, color = Brand.RoosterRed) }
    }
}

/** مراحل الفريق + إيقاف مؤقت / إكمال / إلغاء. */
@Composable
private fun StageBar(st: RoomState, onControl: (String) -> Unit) {
    val idx = STAGES.indexOfFirst { it.first == st.stage }
    Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState())) {
            STAGES.forEachIndexed { i, (_, name) ->
                val c = when {
                    !st.busy && st.plan.isNotEmpty() -> Color(0xFF2E9E5B)
                    i < idx -> Color(0xFF2E9E5B)
                    i == idx -> Brand.SunnyOrange
                    else -> Brand.Muted
                }
                Chip((if (i < idx || !st.busy) "✓ " else if (i == idx) "● " else "") + name, c)
            }
        }
        if (st.busy && st.jobId != null) {
            TextButton({ onControl(if (st.paused) "resume" else "pause") }) { Text(if (st.paused) "كمّل" else "إيقاف مؤقت", fontSize = 12.sp) }
            TextButton({ onControl("cancel") }) { Text("إلغاء", fontSize = 12.sp, color = Brand.RoosterRed) }
        }
    }
}

@Composable
private fun PlanCard(plan: List<String>) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Color.White).padding(10.dp)) {
        Text("الخطة", fontWeight = FontWeight.Bold, color = Brand.VividPurple, fontSize = 12.sp)
        plan.forEach { Text("• $it", fontSize = 12.sp, color = Brand.Charcoal) }
    }
}

/** نتيجة فحص المحرك لكل حركة (الي فشل ينكتب سببه). */
@Composable
private fun ChecksCard(checks: List<AgentsClient.TaskCheck>) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Color.White).padding(10.dp)) {
        Text("فحص المحرك", fontWeight = FontWeight.Bold, color = Brand.RoosterRed, fontSize = 12.sp)
        checks.forEach { t ->
            Text("${t.id}: " + if (t.ok) "كل الفحوصات نجحت ✅" else "بيها ملاحظات", fontSize = 12.sp, fontWeight = FontWeight.Bold,
                color = if (t.ok) Color(0xFF2E9E5B) else Brand.RoosterRed)
            t.checks.forEach { c -> Text((if (c.ok) "✓ " else "✗ ") + c.note, fontSize = 11.sp, color = if (c.ok) Brand.Charcoal else Brand.RoosterRed) }
        }
    }
}

/** معاينة النتيجة (بداية/نص/نهاية) + اعتماد أو رفض. ما ينحفظ شي بدون موافقتك. */
@Composable
private fun ApproveCard(st: RoomState, onApprove: (Boolean) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = 6.dp).clip(RoundedCornerShape(16.dp)).background(Color(0xFFFFF4E8)).padding(10.dp)) {
        Text("معاينة النتيجة", fontWeight = FontWeight.Bold, color = Brand.SunnyOrange, fontSize = 13.sp)
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 6.dp)) {
            st.previews.forEachIndexed { i, b ->
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(end = 6.dp)) {
                    androidx.compose.foundation.Image(b, null, Modifier.height(86.dp).clip(RoundedCornerShape(10.dp)).background(Color.White))
                    Text(listOf("البداية", "النص", "النهاية").getOrElse(i) { "" }, fontSize = 10.sp, color = Brand.Muted)
                }
            }
        }
        Row {
            TextButton({ onApprove(true) }) { Text("اعتماد وحفظ كمشروع جديد", fontWeight = FontWeight.Bold, color = Color(0xFF2E9E5B)) }
            TextButton({ onApprove(false) }) { Text("رفض", color = Brand.RoosterRed) }
        }
    }
}
