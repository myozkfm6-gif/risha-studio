package com.risha.studio.workspace

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

/** أسماء الجسيمات بالعربي (نفس أنواع النواة fx::PRESETS). */
val PARTICLES_AR = linkedMapOf(
    "rain" to "مطر", "snow" to "ثلج", "sparks" to "شرار", "smoke" to "دخان", "bubbles" to "فقاعات",
    "leaves" to "أوراق", "confetti" to "قصاصات", "stars" to "نجوم تلمع", "dust" to "غبار", "fire" to "نار",
)

private val FX_AR = mapOf(
    "spring" to "نابض", "look_at" to "نظر نحو", "stretch_to" to "تمطط للهدف", "driver" to "مشغّل", "copy_loc" to "يلحق المكان", "copy_rot" to "نسخ دوران", "wiggle" to "اهتزاز ناعم",
    "squash" to "تمطيط وانضغاط", "ik_pin" to "تثبيت IK", "gaze" to "العيون تتابع", "shake" to "اهتزاز الكاميرا", "parallax" to "عمق الطبقة", "particles" to "جسيمات",
)

/** إعدادات النابض الجاهزة: الصلابة، التخميد، الجاذبية، الريح. */
private val SPRING_PRESETS = listOf(
    "ذيل" to floatArrayOf(0.12f, 0.16f, 0.6f, 0f),
    "شعر" to floatArrayOf(0.15f, 0.2f, 0.8f, 0f),
    "أذن" to floatArrayOf(0.25f, 0.25f, 0.3f, 0f),
    "ملابس" to floatArrayOf(0.1f, 0.18f, 1.0f, 0f),
    "جيلي" to floatArrayOf(0.08f, 0.06f, 0f, 0f),
    "بالريح" to floatArrayOf(0.14f, 0.2f, 0.5f, 0.8f),
)

fun WorkState.fxState(): Pair<JSONArray, JSONObject?> {
    val s = project.call("summary", touch = false) as JSONObject
    return (s.optJSONArray("fx") ?: JSONArray()) to s.optJSONObject("camera")
}

fun WorkState.setFx(list: JSONArray, camera: JSONObject? = fxState().second, msg: String? = null) {
    try {
        project.exec(obj("op" to "replace_fx", "fx" to list, "camera" to camera))
        msg?.let { message = it }
    } catch (e: Exception) {
        message = e.message
    }
}

fun WorkState.addFx(fx: JSONObject, msg: String) {
    val (list, cam) = fxState()
    list.put(fx)
    setFx(list, cam, msg)
}

private fun WorkState.cameraKey(channel: String, value: Float) = try {
    project.exec(obj("op" to "set_key", "target" to obj("type" to "camera"), "channel" to channel, "frame" to st0(frame), "value" to value, "interp" to obj("kind" to "ease")))
} catch (e: Exception) { message = e.message; null }

private fun st0(f: Int) = f.toFloat()

@Composable
fun FxPanel(st: WorkState, onClose: () -> Unit) {
    val (list, cam) = remember(st.tick) { runCatching { st.fxState() }.getOrDefault(JSONArray() to null) }
    val tree = rememberTree(st)
    val bones = tree?.bones.orEmpty()
    val boneName = { id: Long -> bones.firstOrNull { it.id == id }?.name ?: "#$id" }
    val sel = st.selBone
    var lookTarget by remember { mutableStateOf<Long?>(null) }
    RigPanelBox("الفيزياء والمؤثرات", onClose) {
        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("كلها حية: تشتغل بالمعاينة والتصدير، وتتراجع عنها بزر التراجع.", fontSize = 11.sp, color = Brand.Muted)
            AssistChip({ st.rigOp("auto_physics") { "انضافت فيزياء لـ${(it as JSONObject).getInt("added")} عظمة (ذيل، أذن، شعر، ملابس)" } },
                { Text("فيزياء تلقائية للشخصية") }, leadingIcon = { Icon(Ic.Wand, Brand.SunnyOrange, 16.dp) })

            Section("العظمة المختارة: ${sel?.let(boneName) ?: "اختار عظمة من اللوحة"}")
            if (sel != null) {
                Text("نابض (حركة ثانوية تتأخر وترتد):", fontSize = 11.sp)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    SPRING_PRESETS.forEach { (n, v) ->
                        AssistChip({ st.addFx(obj("type" to "spring", "bone" to sel, "stiffness" to v[0], "damping" to v[1], "gravity" to v[2], "wind" to v[3]), "انضاف نابض «$n»") }, { Text(n, fontSize = 11.sp) })
                    }
                }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    AssistChip({ st.addFx(obj("type" to "wiggle", "bone" to sel, "channel" to "rot", "amp" to 0.06f, "freq" to 0.35f, "seed" to sel.toInt()), "انضاف تنفّس/طفو ناعم") }, { Text("تنفّس", fontSize = 11.sp) })
                    AssistChip({ st.addFx(obj("type" to "wiggle", "bone" to sel, "channel" to "rot", "amp" to 0.04f, "freq" to 6f, "seed" to sel.toInt()), "انضاف ارتجاف") }, { Text("ارتجاف", fontSize = 11.sp) })
                    AssistChip({ st.addFx(obj("type" to "wiggle", "bone" to sel, "channel" to "y", "amp" to 8f, "freq" to 0.5f, "seed" to sel.toInt()), "انضاف طفو") }, { Text("طفو", fontSize = 11.sp) })
                    AssistChip({ st.addFx(obj("type" to "squash", "bone" to sel, "amount" to 0.12f), "انضاف تمطيط كرتوني حسب السرعة") }, { Text("تمطيط", fontSize = 11.sp) })
                }
                Text("نظر نحو عظمة هدف:", fontSize = 11.sp)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    bones.filter { it.id != sel }.take(40).forEach { b ->
                        FilterChip(lookTarget == b.id, { lookTarget = b.id }, { Text(ArNames.ar(b.name), fontSize = 11.sp) })
                    }
                }
                lookTarget?.let { t ->
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        AssistChip({ st.addFx(obj("type" to "look_at", "bone" to sel, "target" to t), "${boneName(sel)} صار يباوع على ${boneName(t)}") }, { Text("يباوع عليها", fontSize = 11.sp) })
                        AssistChip({ st.addFx(obj("type" to "copy_rot", "bone" to sel, "source" to t, "factor" to 0.5f), "${boneName(sel)} يلحق دوران ${boneName(t)} بالنص") }, { Text("يلحق دورانها", fontSize = 11.sp) })
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        AssistChip({ st.addFx(obj("type" to "stretch_to", "bone" to sel, "target" to t), "${boneName(sel)} يتمطط لحد ${boneName(t)}") }, { Text("يتمطط لها", fontSize = 11.sp) })
                        AssistChip({ st.addFx(obj("type" to "copy_loc", "bone" to sel, "source" to t), "${boneName(sel)} يلحق مكان ${boneName(t)}") }, { Text("يلحق مكانها", fontSize = 11.sp) })
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        AssistChip({ st.addFx(obj("type" to "driver", "bone" to sel, "channel" to "sy", "source" to t, "source_channel" to "rot", "factor" to 0.6f), "دوران ${boneName(t)} يمطّ ${boneName(sel)}") }, { Text("دورانها يمطّها", fontSize = 11.sp) })
                        AssistChip({ st.addFx(obj("type" to "driver", "bone" to sel, "channel" to "rot", "source" to t, "source_channel" to "x", "factor" to 0.02f), "حركة ${boneName(t)} يمين ويسار تلف ${boneName(sel)}") }, { Text("حركتها تلفها", fontSize = 11.sp) })
                    }
                }
            }

            Section("جسيمات")
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                PARTICLES_AR.forEach { (k, v) ->
                    AssistChip({
                        val p = obj("type" to "particles", "preset" to k, "seed" to (list.length() + 1))
                        if (k in setOf("sparks", "smoke", "fire", "dust", "bubbles") && sel != null) p.put("bone", sel)
                        st.addFx(p, "انضاف «$v»" + if (p.has("bone")) " يطلع من ${boneName(sel!!)}" else "")
                    }, { Text(v, fontSize = 11.sp) })
                }
            }

            Section("الكاميرا")
            Text("التقريب الآن ${((cam?.optDouble("zoom", 1.0) ?: 1.0) * 100).roundToInt()}٪ · المفاتيح تنحط على الإطار ${st.frame}", fontSize = 11.sp, color = Brand.Muted)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(1f to "عادي", 1.25f to "تقريب", 1.6f to "قريب جداً", 0.8f to "بعيد").forEach { (z, n) ->
                    AssistChip({ st.cameraKey("sx", z); st.message = "مفتاح تقريب $n على الإطار ${st.frame}" }, { Text(n, fontSize = 11.sp) })
                }
                AssistChip({ st.cameraKey("x", -120f) }, { Text("يسار", fontSize = 11.sp) })
                AssistChip({ st.cameraKey("x", 0f); st.cameraKey("y", 0f) }, { Text("وسط", fontSize = 11.sp) })
                AssistChip({ st.cameraKey("x", 120f) }, { Text("يمين", fontSize = 11.sp) })
                AssistChip({ st.addFx(obj("type" to "shake", "from" to st.frame, "to" to st.frame + 18, "amp" to 10f, "freq" to 14f), "انضاف اهتزاز كاميرا من الإطار ${st.frame}") }, { Text("اهتزاز", fontSize = 11.sp) })
            }

            Section("كاميرا ثلاثية الأبعاد")
            Text("كل طبقة إلها عمق (من لوحة الطبقة)، والكاميرا تتقرب لكدام أو ترجع لورا. البعيد يصغر ويتحرك أبطأ.", fontSize = 11.sp, color = Brand.Muted)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(0f to "بمكانها", 300f to "تقدّم شوية", 800f to "تقدّم هواية", -400f to "ارجع لورا").forEach { (z, n) ->
                    AssistChip({ st.cameraKey("z", z); st.message = "مفتاح كاميرا «$n» على الإطار ${st.frame}" }, { Text(n, fontSize = 11.sp) })
                }
            }

            Section("عمق الطبقة الحالية مع الكاميرا")
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(0f to "ثابتة (سماء)", 0.3f to "بعيدة", 0.6f to "وسط", 1f to "عادية", 1.4f to "مقدمة").forEach { (d, n) ->
                    AssistChip({
                        val (l, c) = st.fxState()
                        val out = JSONArray()
                        for (i in 0 until l.length()) { val f = l.getJSONObject(i); if (!(f.optString("type") == "parallax" && f.optLong("layer") == st.layerId)) out.put(f) }
                        if (d != 1f) out.put(obj("type" to "parallax", "layer" to st.layerId, "depth" to d))
                        st.setFx(out, c, "عمق الطبقة صار «$n»")
                    }, { Text(n, fontSize = 11.sp) })
                }
            }

            Section("المؤثرات الموجودة (${list.length()})")
            for (i in 0 until list.length()) {
                val f = list.getJSONObject(i)
                val type = f.optString("type")
                val what = when (type) {
                    "particles" -> PARTICLES_AR[f.optString("preset")] ?: f.optString("preset")
                    "shake" -> "من ${f.optInt("from")} إلى ${f.optInt("to")}"
                    "parallax" -> "عمق ${f.optDouble("depth")}"
                    "gaze" -> boneName(f.optLong("target"))
                    "ik_pin" -> "سلسلة ${f.optLong("chain")}"
                    else -> boneName(f.optLong("bone"))
                }
                Column {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${FX_AR[type] ?: type} · $what", fontSize = 12.sp, modifier = Modifier.weight(1f), fontWeight = FontWeight.Bold, color = Brand.DeepPurple)
                        ToolButton(Ic.Trash, "حذف", tint = Brand.RoosterRed) {
                            val out = JSONArray(); for (k in 0 until list.length()) if (k != i) out.put(list.get(k))
                            st.setFx(out, cam, null)
                        }
                    }
                    if (type == "spring") {
                        FxSlider("الليونة", 1f - f.optDouble("stiffness", 0.18).toFloat(), 0f..0.99f) { v -> st.patchFx(i) { it.put("stiffness", 1f - v) } }
                        FxSlider("الارتداد", 1f - f.optDouble("damping", 0.22).toFloat(), 0f..1f) { v -> st.patchFx(i) { it.put("damping", 1f - v) } }
                        FxSlider("الجاذبية", f.optDouble("gravity", 0.0).toFloat(), 0f..3f) { v -> st.patchFx(i) { it.put("gravity", v) } }
                        FxSlider("الريح", f.optDouble("wind", 0.0).toFloat(), 0f..3f) { v -> st.patchFx(i) { it.put("wind", v) } }
                        FilterChip(f.optBoolean("collide"), { st.patchFx(i) { it.put("collide", !f.optBoolean("collide")) } }, { Text("يصطدم بالجسم وما يدخل بيه", fontSize = 12.sp) })
                    }
                    if (type == "particles") {
                        FxSlider("الكثافة", f.optDouble("rate", 0.0).toFloat(), 0f..200f) { v -> st.patchFx(i) { it.put("rate", v) } }
                        FxSlider("الحجم", f.optDouble("size", 1.0).toFloat(), 0.2f..4f) { v -> st.patchFx(i) { it.put("size", v) } }
                        FxSlider("السرعة", f.optDouble("speed", 1.0).toFloat(), 0.1f..4f) { v -> st.patchFx(i) { it.put("speed", v) } }
                    }
                    if (type == "wiggle") FxSlider("السعة", f.optDouble("amp", 0.1).toFloat(), 0f..(if (f.optString("channel") == "rot") 0.6f else 40f)) { v -> st.patchFx(i) { it.put("amp", v) } }
                    if (type == "shake") FxSlider("القوة", f.optDouble("amp", 8.0).toFloat(), 0f..40f) { v -> st.patchFx(i) { it.put("amp", v) } }
                }
            }
        }
    }
}

@Composable
private fun Section(t: String) = Text(t, fontSize = 12.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 6.dp))

/** منزلق يرسل أمراً واحداً عند الإفلات (حتى التراجع يكون خطوة وحدة). */
@Composable
private fun FxSlider(label: String, value: Float, range: ClosedFloatingPointRange<Float>, onDone: (Float) -> Unit) {
    var v by remember(value) { mutableFloatStateOf(value) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, fontSize = 11.sp, modifier = Modifier.width(56.dp))
        Slider(v, { v = it }, Modifier.weight(1f).height(28.dp), valueRange = range, onValueChangeFinished = { onDone(v) })
    }
}

fun WorkState.patchFx(i: Int, edit: (JSONObject) -> Unit) {
    val (l, c) = fxState()
    if (i >= l.length()) return
    edit(l.getJSONObject(i))
    setFx(l, c)
}
