package com.risha.studio.workspace

import android.content.Context
import android.view.KeyEvent
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Text

/** اختصارات لوحة المفاتيح، وتنغيّر من «ميزات إضافية». */
object Shortcuts {
    class Action(val id: String, val label: String, val key: Int, val run: (WorkState) -> Unit)

    val ACTIONS = listOf(
        Action("play", "تشغيل وإيقاف", KeyEvent.KEYCODE_SPACE) { it.playing = !it.playing },
        Action("undo", "تراجع", KeyEvent.KEYCODE_Z) { st -> st.run { st.project.undo() }; st.refreshBox() },
        Action("redo", "إعادة", KeyEvent.KEYCODE_Y) { st -> st.run { st.project.redo() }; st.refreshBox() },
        Action("next", "الإطار الجاي", KeyEvent.KEYCODE_PERIOD) { st -> st.playing = false; st.frame = (st.frame + 1).coerceAtMost(st.project.summary.frames - 1) },
        Action("prev", "الإطار السابق", KeyEvent.KEYCODE_COMMA) { st -> st.playing = false; st.frame = (st.frame - 1).coerceAtLeast(0) },
        Action("brush", "الفرشاة", KeyEvent.KEYCODE_B) { it.mode = Mode.Draw; it.tool = Tool.Brush },
        Action("eraser", "الممحاة", KeyEvent.KEYCODE_E) { it.mode = Mode.Draw; it.tool = Tool.Eraser },
        Action("select", "التحديد", KeyEvent.KEYCODE_V) { it.mode = Mode.Draw; it.tool = Tool.Select },
        Action("onion", "قشر البصل", KeyEvent.KEYCODE_O) { it.onion = !it.onion },
        Action("flip", "قلب العرض", KeyEvent.KEYCODE_F) { it.toggleFlipView() },
    )

    /** مساحة العمل المفتوحة. */
    var target: WorkState? = null
    var capture by mutableStateOf<String?>(null)
    private var custom = mutableStateMapOf<String, Int>()
    private var loaded = false

    fun load(ctx: Context) {
        if (loaded) return
        loaded = true
        val p = ctx.getSharedPreferences("shortcuts", Context.MODE_PRIVATE)
        ACTIONS.forEach { a -> if (p.contains(a.id)) custom[a.id] = p.getInt(a.id, a.key) }
    }

    fun keyOf(a: Action) = custom[a.id] ?: a.key

    fun set(ctx: Context, id: String, key: Int) {
        ACTIONS.filter { it.id != id && keyOf(it) == key }.forEach { custom[it.id] = 0 }
        custom[id] = key
        ctx.getSharedPreferences("shortcuts", Context.MODE_PRIVATE).edit().apply { ACTIONS.forEach { putInt(it.id, keyOf(it)) } }.apply()
    }

    fun reset(ctx: Context) { custom.clear(); ctx.getSharedPreferences("shortcuts", Context.MODE_PRIVATE).edit().clear().apply() }

    /** ينده من النشاط بس للأزرار الي ما أخذها حقل كتابة. */
    fun key(e: KeyEvent): Boolean {
        val st = target ?: return false
        if (e.action != KeyEvent.ACTION_DOWN || e.repeatCount > 0) return false
        val a = ACTIONS.firstOrNull { keyOf(it) == e.keyCode } ?: return false
        a.run(st)
        return true
    }
}

@Composable
fun ShortcutList(ctx: Context) {
    LaunchedEffect(Unit) { Shortcuts.load(ctx) }
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    Column(Modifier.fillMaxWidth()) {
        Shortcuts.ACTIONS.forEach { a ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(a.label, Modifier.weight(1f), fontSize = 13.sp)
                val k = Shortcuts.keyOf(a)
                TextButton({ Shortcuts.capture = a.id; runCatching { focus.requestFocus() } }) {
                    Text(if (Shortcuts.capture == a.id) "اضغط زر…" else if (k == 0) "بدون" else KeyEvent.keyCodeToString(k).removePrefix("KEYCODE_"), color = Brand.DeepPurple)
                }
            }
        }
        // عنصر مخفي ياخذ الضغطة وقت التعيين
        Box(Modifier.height(1.dp).fillMaxWidth()
            .onPreviewKeyEvent { e -> val code = e.nativeKeyEvent.keyCode; e.nativeKeyEvent.action == KeyEvent.ACTION_DOWN && (Shortcuts.capture?.let { Shortcuts.set(ctx, it, code); Shortcuts.capture = null; true } ?: false) }
            .focusRequester(focus).focusable())
        TextButton({ Shortcuts.reset(ctx) }) { Text("رجّع الافتراضية") }
    }
}

