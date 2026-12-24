package com.risha.studio.workspace

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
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
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Brand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray

/** عيب بمفصل: قبل وبعد الإصلاح وهو ملوي. */
class JointFault(val bone: Long, val name: String, val kind: String, val before: Bitmap?, val after: Bitmap?) {
    val why: String get() = when (kind) { "pinch" -> "ينعصر من ينثني"; "tear" -> "ينشگ وينمط من ينثني"; else -> "تبين فتحة بين القطعتين" }
}

/** يفحص كل المفاصل ويصور كل عيب قبل وبعد على نسخة جانبية: المشروع ما يتغير. */
fun jointFaults(p: Project): List<JointFault> {
    val list = p.query("joints_scan", obj()) as JSONArray
    if (list.length() == 0) return emptyList()
    val bytes = p.saveBytes()
    val (old, _) = Project.openBytes(bytes, null); val (new, _) = Project.openBytes(bytes, null)
    try {
        new.call("joints_fix", obj())
        return (0 until list.length()).map { i ->
            val f = list.getJSONObject(i)
            fun shot(q: Project): Bitmap? = runCatching {
                q.call("exec", obj("op" to "set_key", "target" to obj("type" to "bone", "id" to f.getLong("bone")), "channel" to "rot", "frame" to 0, "value" to f.getDouble("rot") + 1.3))
                val half = f.getDouble("half").toFloat() * 3.2f; val k = 220 / (half * 2)
                val b = Bitmap.createBitmap(220, 220, Bitmap.Config.ARGB_8888); val c = Canvas(b); c.drawColor(-1)
                c.scale(k, k); c.translate(half - f.getDouble("x").toFloat(), half - f.getDouble("y").toFloat())
                Renderer().draw(c, q.drawList(0f), q::bitmap); q.undo(); b
            }.getOrNull()
            JointFault(f.getLong("bone"), f.getString("name"), f.getString("kind"), if (i < 12) shot(old) else null, if (i < 12) shot(new) else null)
        }
    } finally { old.close(); new.close() }
}

@Composable
fun JointFixerDialog(st: WorkState, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    val found by produceState<Result<List<JointFault>>?>(null) { value = withContext(Dispatchers.Default) { runCatching { jointFaults(st.project) } } }
    fun fix(bone: Long?) { busy = true; scope.launch {
        val r = withContext(Dispatchers.Default) { runCatching { st.project.call("joints_fix", if (bone == null) obj() else obj("bone" to bone)) as JSONArray } }
        busy = false; st.touch()
        st.message = r.fold({ a -> if (a.length() == 0) "ما گدرت أحسّن هالمفاصل أكثر، فخليتها مثل ما هي." else "انصلح ${a.length()} ${if (a.length() == 1) "مفصل" else "مفاصل"}. شكل الشخصية وهي واگفة ما تغير، وتكدر تتراجع." }, { "ما گدرت أصلح: ${it.message}" })
        onDismiss()
    } }
    AlertDialog(onDismissRequest = { if (!busy) onDismiss() }, title = { Text("مصلّح المفاصل") }, text = {
        Column(Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val r = found
            when {
                r == null || busy -> { Text(if (busy) "أصلح…" else "ألوي كل كوع وركبة وأشوف شنو يصير…", fontSize = 13.sp); LinearProgressIndicator(Modifier.fillMaxWidth()) }
                r.isFailure -> Text("ما گدرت أفحص: ${r.exceptionOrNull()?.message}", fontSize = 13.sp)
                r.getOrThrow().isEmpty() -> Text("كل المفاصل سليمة. لويت كل كوع وركبة وما لگيت عصر ولا شگ ولا فتحات.", fontSize = 13.sp)
                else -> r.getOrThrow().forEach { f ->
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) { Text(f.name, fontWeight = FontWeight.Bold, fontSize = 14.sp); Text(f.why, fontSize = 12.sp, color = Brand.RoosterRed) }
                            TextButton({ fix(f.bone) }) { Text("صلّحه") }
                        }
                        if (f.before != null && f.after != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf("قبل" to f.before, "بعد" to f.after).forEach { (t, b) -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Image(b.asImageBitmap(), t, Modifier.size(110.dp).clip(RoundedCornerShape(10.dp)).background(Color.White)); Text(t, fontSize = 11.sp, color = Brand.Muted)
                            } }
                        }
                    }
                }
            }
        }
    }, confirmButton = { if (found?.getOrNull()?.isNotEmpty() == true) Button({ fix(null) }, enabled = !busy) { Text("صلّح الكل") } }, dismissButton = { TextButton(onDismiss, enabled = !busy) { Text("إغلاق") } })
}
