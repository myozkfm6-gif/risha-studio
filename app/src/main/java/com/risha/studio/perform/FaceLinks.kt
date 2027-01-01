package com.risha.studio.perform

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Text
import org.json.JSONArray
import org.json.JSONObject

/** إشارات وجه إضافية تنربط بأي عصا. [side] يعني يمين ويسار (محور أفقي)، والباقي فوق وتحت. */
enum class FaceSignal(val key: String, val label: String, val side: Boolean, private val plus: List<String>, private val minus: List<String> = emptyList()) {
    Cheek("cheek", "نفخ الخدين", false, listOf("cheekPuff")),
    Tongue("tongue", "طلعة اللسان", false, listOf("tongueOut")),
    Nose("nose", "كمشة الخشم", false, listOf("noseSneerLeft", "noseSneerRight")),
    Squint("squint", "تضييق العين", false, listOf("eyeSquintLeft", "eyeSquintRight")),
    Wide("wide", "توسيع العين", false, listOf("eyeWideLeft", "eyeWideRight")),
    Mouth("mouth_side", "الفم يمين ويسار", true, listOf("mouthRight"), listOf("mouthLeft")),
    Jaw("jaw_side", "الحنك يمين ويسار", true, listOf("jawRight"), listOf("jawLeft"));

    fun read(s: JSONObject): Float {
        fun avg(l: List<String>) = if (l.isEmpty()) 0f else l.sumOf { s.optDouble(it, 0.0) }.toFloat() / l.size
        return (avg(plus) - avg(minus)).coerceIn(-1f, 1f)
    }
}

class Trigger(val id: Long, val name: String, val options: List<String>)

fun triggerList(p: Project): List<Trigger> {
    val a = (p.call("smart_list", JSONObject(), touch = false) as JSONObject).getJSONArray("switches")
    return (0 until a.length()).map { i ->
        val o = a.getJSONObject(i); val n = o.getJSONArray("options")
        Trigger(o.getLong("id"), o.getString("name"), (0 until minOf(n.length(), 8)).map(n::getString))
    }
}

fun faceLinks(p: Project): Map<String, Long> = runCatching {
    val o = JSONObject(p.summary.meta["face_links"] ?: "{}")
    o.keys().asSequence().associateWith { o.getLong(it) }
}.getOrDefault(emptyMap())

@Composable
fun FaceLinksDialog(st: com.risha.studio.workspace.WorkState, onClose: () -> Unit) {
    var links by remember { mutableStateOf(faceLinks(st.project)) }
    val sticks = remember { st.cachedControllers().map { it.id to it.name } }
    AlertDialog(onDismissRequest = onClose, confirmButton = { TextButton(onClose) { Text("تم") } }, title = { Text("اربط الوجه بالعصي") }, text = {
        Column(Modifier.heightIn(max = 380.dp).verticalScroll(rememberScrollState())) {
            if (sticks.isEmpty()) Text("ماكو عصي تحكم بالمشروع. سوّي عصا أول.", fontSize = 13.sp, color = Brand.Muted)
            else Text("وقت التسجيل العصا المربوطة تتحرك ويا وجهك وتنكتب مفاتيح.", fontSize = 12.sp, color = Brand.Muted)
            if (sticks.isNotEmpty()) FaceSignal.entries.forEach { sig ->
                var open by remember { mutableStateOf(false) }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(sig.label, Modifier.weight(1f), fontSize = 13.sp)
                    Box {
                        TextButton({ open = true }) { Text(sticks.firstOrNull { it.first == links[sig.key] }?.second ?: "بدون", color = Brand.DeepPurple) }
                        DropdownMenu(open, { open = false }) {
                            (listOf(0L to "بدون") + sticks).forEach { (id, n) -> DropdownMenuItem({ Text(n) }, {
                                open = false
                                links = if (id == 0L) links - sig.key else links + (sig.key to id)
                                st.run { st.project.call("set_meta", obj("key" to "face_links", "value" to JSONObject(links as Map<*, *>).toString())) }
                            }) }
                        }
                    }
                }
            }
        }
    })
}
