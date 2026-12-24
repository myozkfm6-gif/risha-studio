package com.risha.studio.workspace

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.home.CastStore
import com.risha.studio.home.Examples
import com.risha.studio.home.ProjectStore
import com.risha.studio.home.shareFile
import com.risha.studio.ui.AlertDialog
import com.risha.studio.ui.Brand
import com.risha.studio.ui.Ic
import com.risha.studio.ui.Icon
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private class Pick(val title: String, val mine: CastStore.Member? = null, val thumb: () -> Bitmap?, val bytes: () -> ByteArray)
enum class CastTab(val label: String) { Mine("مخزن شخصياتي"), Projects("من مشاريعي"), Examples("من الأمثلة") }

/** مخزن الشخصيات: تحفظ شخصية من المشهد، وتضيف أي شخصية (من المخزن أو مشروع أو مثال) بعظامها وحركتها جنب الموجودين. */
@Composable
fun AddCharacterDialog(st: WorkState, start: CastTab? = null, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val cast = remember { CastStore(ctx) }
    var busy by remember { mutableStateOf(false) }
    var rev by remember { mutableIntStateOf(0) }
    var tab by remember { mutableStateOf(start ?: if (cast.list().isEmpty()) CastTab.Projects else CastTab.Mine) }
    var saving by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf<CastStore.Member?>(null) }
    var dropping by remember { mutableStateOf<CastStore.Member?>(null) }
    val picks by produceState<List<Pick>?>(null, tab, rev) {
        value = null
        value = withContext(Dispatchers.IO) { when (tab) {
            CastTab.Mine -> cast.list().map { m -> Pick(m.name, m, { cast.thumb(m) }, { m.file.readBytes() }) }
            CastTab.Projects -> ProjectStore(ctx).let { store -> store.list().filter { it.file != st.project.file }.map { e -> Pick("${e.number}. ${e.name}", null, { store.thumb(e) }, { e.file.readBytes() }) } }
            CastTab.Examples -> Examples.ensureIndex(ctx).filter { it.kind != "scene" }.map { e -> Pick(e.title, null, { Examples.thumb(ctx, e) }, { Examples.bytes(ctx, e) }) }
        } }
    }
    AlertDialog(onDismissRequest = { if (!busy) onDismiss() }, title = { Text("شخصيات للمشهد") }, text = {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                CastTab.entries.forEach { t -> FilterChip(tab == t, { tab = t }, { Text(t.label, fontSize = 12.sp) }, enabled = !busy) }
            }
            if (tab == CastTab.Mine && st.project.summary.bones.isNotEmpty()) OutlinedButton({ saving = true }, enabled = !busy) { Icon(Ic.Download, Brand.SunnyOrange, 18.dp); Spacer(Modifier.width(6.dp)); Text("احفظ شخصية من هالمشهد") }
            val list = picks
            if (list == null || busy) Box(Modifier.fillMaxWidth().height(160.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            else if (list.isEmpty()) Text(if (tab == CastTab.Mine) "المخزن فارغ. احفظ شخصية من المشهد، وتلكاها بكل مشاريعك." else "ماكو مشاريع ثانية بعد.", fontSize = 13.sp)
            else LazyVerticalGrid(GridCells.Adaptive(104.dp), Modifier.heightIn(max = 380.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(list) { p ->
                    val bmp by produceState<Bitmap?>(null, p) { value = withContext(Dispatchers.IO) { runCatching { p.thumb() }.getOrNull() } }
                    Column(Modifier.clip(RoundedCornerShape(10.dp)).clickable {
                        busy = true
                        scope.launch {
                            val r = runCatching { val b = withContext(Dispatchers.IO) { p.bytes() }; st.project.addCharacter(b) }
                            busy = false
                            r.onSuccess { st.clearSelection(); st.message = "انضافت «${p.title}» للمشهد بعظامها وحركتها. تكدر تتراجع عنها." }
                                .onFailure { st.message = "ما انضافت الشخصية: ${it.message}" }
                            onDismiss()
                        }
                    }, horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.fillMaxWidth().height(84.dp).background(Color.White, RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) {
                            bmp?.let { Image(it.asImageBitmap(), p.title, Modifier.fillMaxSize().padding(4.dp)) }
                            p.mine?.let { m ->
                                var menu by remember { mutableStateOf(false) }
                                Box(Modifier.align(Alignment.TopEnd)) {
                                    Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).clickable { menu = true }, contentAlignment = Alignment.Center) { Icon(Ic.More, Brand.DeepPurple, 18.dp) }
                                    DropdownMenu(menu, { menu = false }) {
                                        DropdownMenuItem({ Text("شارك الملف") }, { menu = false; shareFile(ctx, m.file, "application/octet-stream") })
                                        DropdownMenuItem({ Text("غيّر الاسم") }, { menu = false; renaming = m })
                                        DropdownMenuItem({ Text("احذف", color = Brand.RoosterRed) }, { menu = false; dropping = m })
                                    }
                                }
                            }
                        }
                        Text(p.title, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }, confirmButton = { TextButton(onDismiss, enabled = !busy) { Text("إغلاق") } })

    if (saving) SaveCharacterDialog(st, cast, { saving = false }) { saving = false; rev++ }
    renaming?.let { m -> NameDialog("اسم الشخصية", m.name, { renaming = null }) { n -> cast.rename(m, n); renaming = null; rev++ } }
    dropping?.let { m -> AlertDialog(onDismissRequest = { dropping = null }, title = { Text("تحذف «${m.name}» من المخزن؟") }, text = { Text("المشاهد الي بيها الشخصية ما تتأثر.") },
        confirmButton = { TextButton({ cast.delete(m); dropping = null; rev++ }) { Text("احذف", color = Brand.RoosterRed) } }, dismissButton = { TextButton({ dropping = null }) { Text("إلغاء") } }) }
}

@Composable
private fun NameDialog(title: String, first: String, onDismiss: () -> Unit, onDone: (String) -> Unit) {
    var name by remember { mutableStateOf(first) }
    AlertDialog(onDismissRequest = onDismiss, title = { Text(title) }, text = { OutlinedTextField(name, { name = it.take(50) }, singleLine = true) },
        confirmButton = { TextButton({ onDone(name.trim()) }, enabled = name.isNotBlank()) { Text("تم") } }, dismissButton = { TextButton(onDismiss) { Text("إلغاء") } })
}

@Composable
private fun SaveCharacterDialog(st: WorkState, store: CastStore, onDismiss: () -> Unit, onSaved: () -> Unit) {
    val scope = rememberCoroutineScope()
    val people by produceState(emptyList<Pair<String, String>>()) { value = withContext(Dispatchers.Default) { sceneCharacters(st.project) } }
    var who by remember { mutableStateOf<String?>(null) }
    var name by remember { mutableStateOf(st.project.summary.name) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val pick = who ?: people.firstOrNull()?.first
    AlertDialog(onDismissRequest = { if (!busy) onDismiss() }, title = { Text("احفظ بالمخزن") }, text = {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (people.size > 1) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { people.forEach { (k, v) -> FilterChip(pick == k, { who = k }, { Text(v, fontSize = 12.sp) }) } }
            OutlinedTextField(name, { name = it.take(50) }, label = { Text("اسم الشخصية") }, singleLine = true)
            if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
            error?.let { Text(it, color = Brand.RoosterRed, fontSize = 12.sp) }
        }
    }, confirmButton = { TextButton({
        busy = true; error = null
        scope.launch {
            val r = runCatching { withContext(Dispatchers.Default) { store.save(st.project, if (people.size > 1) pick else null, name.trim(), st.frame.toFloat()) } }
            busy = false; r.onSuccess { onSaved() }.onFailure { error = "ما انحفظت: ${it.message}" }
        }
    }, enabled = !busy && name.isNotBlank()) { Text("احفظ") } }, dismissButton = { TextButton(onDismiss, enabled = !busy) { Text("إلغاء") } })
}
