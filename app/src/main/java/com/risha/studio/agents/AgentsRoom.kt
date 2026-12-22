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
    "you" to (Brand.DeepPurple to Ic.Character),
)

/** حالة الغرفة (منفصلة حتى تنفحص وتنرسم بالاختبارات). */
class RoomState {
    var lines by mutableStateOf(listOf<AgentsClient.Line>())
    var busy by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    var result by mutableStateOf<Project?>(null)
}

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
                st.busy = true; st.error = null; st.result = null
                st.lines = listOf(AgentsClient.Line("you", "إنت", "مشروع رقم ${p.number} «${p.name}»: $req"))
                scope.launch {
                    try {
                        val id = withContext(Dispatchers.IO) { client.submit(p.file, req) }
                        var job: AgentsClient.Job
                        while (true) {
                            job = withContext(Dispatchers.IO) { client.job(id) }
                            st.lines = listOf(st.lines.first()) + job.lines
                            if (job.status != "running") break
                            delay(1200)
                        }
                        if (job.status == "done") {
                            val bytes = withContext(Dispatchers.IO) { client.result(id) }
                            st.result = withContext(Dispatchers.IO) { store.import(bytes, "${p.name} (الوكلاء)").first }
                        } else st.error = job.error.ifBlank { "الفريق ما كمل" }
                    } catch (e: AgentsClient.AgentsError) {
                        st.error = e.message; paired = client.paired
                    } finally { st.busy = false }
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
) {
    var req by remember { mutableStateOf("") }
    val list = rememberLazyListState()
    LaunchedEffect(st.lines.size) { if (st.lines.isNotEmpty()) list.animateScrollToItem(st.lines.size - 1) }
    Column(Modifier.fillMaxSize().background(Brand.bgGradient).padding(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.Spark, Brand.SunnyOrange, 24.dp); Spacer(Modifier.width(8.dp))
            Column(Modifier.weight(1f)) {
                Text("غرفة الوكلاء", fontWeight = FontWeight.ExtraBold, fontSize = 20.sp, color = Brand.DeepPurple)
                Text("المخرج • خبير العظام • المحرّك • الناقد — يشتغلون على السيرفر بمحرك ريشة", fontSize = 11.sp, color = Brand.Muted)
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
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = list, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (st.lines.isEmpty()) item {
                Text("اكتب للفريق شنو تريد، مثلاً: «خلي الشخصية تمشي من بداية اللوحة لنهايتها 6 ثواني وبعدين تلوّح».\nالنتيجة تنحفظ كمشروع جديد، والأصلي يبقى مثل ما هو.",
                    fontSize = 13.sp, color = Brand.Muted, modifier = Modifier.padding(8.dp))
            }
            items(st.lines) { l -> AgentBubble(l) }
            if (st.busy) item { Text("الفريق دا يشتغل…", fontSize = 12.sp, color = Brand.Muted, modifier = Modifier.padding(8.dp)) }
        }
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
