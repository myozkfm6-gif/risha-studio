package com.risha.studio.workspace

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.ui.*
import org.json.JSONObject

/** مكان تشوه: طبقة، من أي إطار لأي إطار، وأسوأ إطار. */
data class Tear(val layer: Long, val name: String, val from: Int, val to: Int, val worst: Int, val stretch: Float, val bones: List<String>)

/** يفحص الفيديو كله على دفعات صغيرة: النسبة تبين، والتطبيق ما يعلق بين دفعة ودفعة. */
fun checkDistortion(p: Project, progress: (Float) -> Unit): List<Tear> {
    val frames = p.summary.frames
    val block = maxOf(8, frames / 25)
    val all = LinkedHashMap<Long, Tear>()
    var f = 0
    while (f < frames) {
        progress(f / frames.toFloat())
        val a = (p.query("check_distortion", obj("from" to f, "to" to f + block)) as JSONObject).getJSONArray("tears")
        for (i in 0 until a.length()) {
            val o = a.getJSONObject(i); val b = o.getJSONArray("bones")
            val t = Tear(o.getLong("layer"), o.getString("name"), o.getInt("from"), o.getInt("to"), o.getInt("worst"), o.getDouble("stretch").toFloat(), (0 until b.length()).map(b::getString))
            val old = all[t.layer]
            all[t.layer] = if (old == null) t else (if (t.stretch > old.stretch) t else old).copy(from = minOf(old.from, t.from), to = maxOf(old.to, t.to))
        }
        f += block
    }
    return all.values.sortedByDescending { it.stretch }
}

/** نتيجة الفحص: كل سطر ينلمس ويروح لأسوأ إطار بيه. */
@Composable
fun TearList(tears: List<Tear>, onGo: (Tear) -> Unit) {
    Text("لگيت ${tears.size} ${if (tears.size == 1) "رسمة تنمط" else "رسمات تنمط"} أكثر من اللازم", fontWeight = FontWeight.Bold, fontSize = 14.sp, color = Brand.RoosterRed)
    Text("المس أي سطر حتى تروح للإطار وتشوفه. إذا المط مقصود، كمّل التصدير.", fontSize = 12.sp, color = Brand.Muted)
    Spacer(Modifier.height(6.dp))
    tears.take(30).forEach { t ->
        Row(Modifier.fillMaxWidth().clickable { onGo(t) }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(t.name, fontWeight = FontWeight.Bold, fontSize = 14.sp, maxLines = 1)
                Text((if (t.from == t.to) "إطار ${t.from + 1}" else "إطار ${t.from + 1} إلى ${t.to + 1}") + if (t.bones.isEmpty()) "" else " · عظام: " + t.bones.joinToString("، "), fontSize = 12.sp, color = Brand.Muted, maxLines = 1)
            }
            Text("روح لإطار ${t.worst + 1}", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = Brand.SunnyOrange)
        }
        HorizontalDivider(color = Brand.Line)
    }
}
