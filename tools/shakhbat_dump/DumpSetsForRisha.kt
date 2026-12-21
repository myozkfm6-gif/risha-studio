// أداة تصدير أماكن شخبط المتجهية (Sets) إلى JSON وسيط تقراه tools/import_shakhbat.py.
//   RISHA_DUMP=/path/out ./gradlew :mersam-core:test --tests DumpSetsForRisha --offline
import com.mersam.art.Cmd
import com.mersam.art.Ink
import com.shakhbat.scene.Sets
import java.io.File
import org.junit.Test

class DumpSetsForRisha {
    private fun f(v: Float) = if (v.isFinite()) "%.3f".format(java.util.Locale.ROOT, v) else "0"
    private fun j(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""
    private fun cmds(c: List<Cmd>) = c.joinToString(",", "[", "]") {
        when (it) {
            is Cmd.Move -> "[\"M\",${f(it.p.x)},${f(it.p.y)}]"
            is Cmd.Line -> "[\"L\",${f(it.p.x)},${f(it.p.y)}]"
            is Cmd.Cubic -> "[\"C\",${f(it.c1.x)},${f(it.c1.y)},${f(it.c2.x)},${f(it.c2.y)},${f(it.p.x)},${f(it.p.y)}]"
            is Cmd.Close -> "[\"Z\"]"
            else -> "[\"?\"]"
        }
    }
    private fun inks(l: List<Ink>) = l.joinToString(",", "[", "]") { "{\"cmds\":${cmds(it.cmds)},\"fill\":${it.fill ?: "null"},\"stroke\":${it.stroke ?: "null"},\"width\":${f(it.width)},\"part\":${j(it.part)}}" }

    @Test fun dumpSets() {
        val out = File(System.getenv("RISHA_DUMP") ?: return).apply { mkdirs() }
        for (id in listOf("street", "park", "beach", "market", "school", "cafe", "room", "hills")) for (seed in listOf(7L, 19L)) {
            val s = Sets.build(id, 1280f, 1280, 720, seed)
            File(out, "set_${id}_$seed.json").writeText("{\"id\":${j(id)},\"seed\":$seed,\"ground\":${f(s.groundY)},\"far\":${inks(s.far)},\"near\":${inks(s.near)},\"lights\":${inks(s.lights)},\"front\":${inks(s.front)}}")
        }
    }
}
