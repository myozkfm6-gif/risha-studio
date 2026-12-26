package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.WritingDialog
import com.risha.studio.ui.tapHidesKeyboard
import android.content.Context
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.EngineError
import org.json.JSONArray
import org.json.JSONObject

/** ماكرو: خطوات مسجّلة (أوامر النواة نفسها) ويا الطبقة والإطار الي انسجلت عليهم، حتى تنعاد على طبقة وإطار ثانيين. */
class Macro(val name: String, val layer: Long, val frame: Int, val steps: JSONArray) {
    fun toJson(): JSONObject = JSONObject().put("name", name).put("layer", layer).put("frame", frame).put("steps", steps)
    companion object { fun from(o: JSONObject) = Macro(o.getString("name"), o.getLong("layer"), o.getInt("frame"), o.getJSONArray("steps")) }
}

object MacroStore {
    /** أداة سوّاها المستخدم، بملف واحد يندز لأي واحد عنده ريشة. */
    fun file(ctx: Context, m: Macro) = java.io.File(java.io.File(ctx.cacheDir, "export").apply { mkdirs() }, m.name.replace(Regex("[\\\\/:*?\"<>|]"), "_") + ".rishatool")
        .apply { writeText(JSONObject().put("risha_tool", 1).put("tool", m.toJson()).toString()) }
    fun read(b: ByteArray): Macro {
        if (b.size > 8_000_000) throw EngineError("الملف كبير")
        val o = JSONObject(String(b)); if (o.optInt("risha_tool") < 1) throw EngineError("صيغة غير معروفة")
        val m = Macro.from(o.getJSONObject("tool")); val n = m.steps.length(); if (n !in 1..5000) throw EngineError("خطوات غير صالحة")
        // الأداة أوامر محرك بس (ما بيها وصول للملفات ولا للنت)
        for (i in 0 until n) { val c = m.steps.getJSONObject(i).getString("m"); if (!c.matches(Regex("[a-z0-9_]{2,40}"))) throw EngineError("خطوة ممنوعة: $c") }
        return m
    }
    private const val KEY = "macros"
    fun load(ctx: Context): List<Macro> = runCatching {
        val a = JSONArray(ctx.getSharedPreferences("risha_macros", Context.MODE_PRIVATE).getString(KEY, "[]"))
        (0 until a.length()).map { Macro.from(a.getJSONObject(it)) }
    }.getOrDefault(emptyList())
    fun save(ctx: Context, list: List<Macro>) {
        ctx.getSharedPreferences("risha_macros", Context.MODE_PRIVATE).edit().putString(KEY, JSONArray(list.map { it.toJson() }).toString()).apply()
    }
}

/** يغيّر أرقام الطبقة والإطار بالخطوة: الطبقة الي انسجلت تصير الطبقة الحالية، والإطارات تنزاح بنفس الفرق. */
private fun shift(v: Number, df: Int): Any = if (v is Int || v is Long) v.toLong() + df else v.toDouble() + df

private fun remap(v: Any?, fromLayer: Long, toLayer: Long, df: Int, key: String?): Any? = when (v) {
    is JSONObject -> JSONObject().also { o -> v.keys().forEach { k -> o.put(k, remap(v.get(k), fromLayer, toLayer, df, k)) } }
    is JSONArray -> JSONArray().also { a -> for (i in 0 until v.length()) a.put(remap(v.get(i), fromLayer, toLayer, df, key)) }
    is Number -> when (key) {
        "layer", "id", "path_layer" -> if (v.toLong() == fromLayer) toLayer else v
        "frame", "from", "to" -> shift(v, df)
        else -> v
    }
    else -> v
}

fun WorkState.startMacro() {
    val steps = JSONArray()
    macroSteps = steps
    macroBase = layerId to frame
    project.recorder = { m, a -> steps.put(JSONObject().put("m", m).put("a", a ?: JSONObject.NULL)) }
    message = "بدأ التسجيل: أي شي تسويه هسه ينسجل"
}

fun WorkState.stopMacro(name: String): Macro? {
    project.recorder = null
    val steps = macroSteps ?: return null
    macroSteps = null
    if (steps.length() == 0) { message = "ما انسجلت ولا خطوة"; return null }
    val (l, f) = macroBase
    return Macro(name, l, f, steps)
}

/** يعيد الماكرو على الطبقة والإطار الحاليين، كله بتراجع واحد. */
fun WorkState.playMacro(m: Macro) = run {
    val df = frame - m.frame
    project.begin()
    try {
        for (i in 0 until m.steps.length()) {
            val s = m.steps.getJSONObject(i)
            val a = s.opt("a")
            // "to" بأمر move_layer هو ترتيب مو إطار: نخليه
            val args = if (a is JSONObject) {
                val r = remap(a, m.layer, layerId, df, null) as JSONObject
                if (r.optString("op") == "move_layer" || s.getString("m") == "move_strokes_to_layer") r.put("to", a.opt("to"))
                r
            } else null
            project.call(s.getString("m"), args)
        }
    } catch (e: Throwable) { project.call("rollback", touch = false); throw EngineError("الماكرو وكف بخطوة: ${e.message}") }
    finally { project.commit() }
    message = "انعاد «${m.name}» (${m.steps.length()} خطوة)"
}

@Composable
fun MacroDialog(st: WorkState, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    var list by remember { mutableStateOf(MacroStore.load(ctx)) }
    var name by remember { mutableStateOf("ماكرو ${list.size + 1}") }
    val recording = st.macroSteps != null
    AlertDialog(properties = WritingDialog, modifier = Modifier.tapHidesKeyboard(), onDismissRequest = onDismiss, title = { Text("الماكرو (تسجيل خطوات وإعادتها)") },
        text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!recording) {
                Text("اضغط «سجّل»، سوّي خطواتك (رسم، طبقات، مفاتيح...)، وارجع اضغط «وكّف». بعدين تكدر تعيدها على أي طبقة وإطار.", fontSize = 12.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button({ st.startMacro(); onDismiss() }) { Text("● سجّل") }
                    val pick = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { u ->
                        if (u != null) runCatching { MacroStore.read(ctx.contentResolver.openInputStream(u)!!.use { it.readBytes() }) }
                            .onSuccess { list = list + it; MacroStore.save(ctx, list) }.onFailure { st.message = "هذا مو ملف أداة ريشة: ${it.message}" }
                    }
                    OutlinedButton({ pick.launch(arrayOf("*/*")) }) { Text("استورد أداة") }
                }
            } else {
                Text("جاري التسجيل: ${st.macroSteps?.length() ?: 0} خطوة", fontSize = 13.sp)
                OutlinedTextField(name, { name = it }, singleLine = true, label = { Text("اسم الماكرو") })
                Button({ st.stopMacro(name.ifBlank { "ماكرو" })?.let { list = list + it; MacroStore.save(ctx, list) } }) { Text("■ وكّف واحفظ") }
            }
            if (list.isNotEmpty()) Text("المحفوظة:", fontSize = 12.sp)
            LazyColumn(Modifier.heightIn(max = 260.dp)) {
                items(list) { m ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${m.name} · ${m.steps.length()} خطوة", Modifier.weight(1f), fontSize = 14.sp)
                        TextButton({ onDismiss(); st.playMacro(m) }, enabled = !recording) { Text("أعِد") }
                        TextButton({ runCatching { com.risha.studio.home.shareFile(ctx, MacroStore.file(ctx, m), "application/json") }.onFailure { st.message = it.message } }) { Text("شارك") }
                        TextButton({ list = list - m; MacroStore.save(ctx, list) }) { Text("احذف") }
                    }
                }
            }
        } },
        confirmButton = { TextButton(onDismiss) { Text("سكّر") } })
}
