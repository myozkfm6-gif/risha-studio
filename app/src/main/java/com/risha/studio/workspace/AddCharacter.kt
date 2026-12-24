package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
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
import com.risha.studio.home.Examples
import com.risha.studio.home.ProjectStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private class Pick(val title: String, val thumb: () -> Bitmap?, val bytes: () -> ByteArray)

/** «شخصية من مشروع ثاني»: تختار مشروع أو مثال، وشخصيته تنضاف للمشهد المفتوح بعظامها وحركتها، جنب الموجودين وعلى نفس الأرض. */
@Composable
fun AddCharacterDialog(st: WorkState, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    val picks by produceState<List<Pick>?>(null) {
        value = withContext(Dispatchers.IO) {
            val store = ProjectStore(ctx)
            store.list().filter { it.file != st.project.file }.map { e -> Pick("${e.number}. ${e.name}", { store.thumb(e) }, { e.file.readBytes() }) } +
                Examples.ensureIndex(ctx).filter { it.kind != "scene" }.map { e -> Pick(e.title, { Examples.thumb(ctx, e) }, { Examples.bytes(ctx, e) }) }
        }
    }
    AlertDialog(onDismissRequest = { if (!busy) onDismiss() }, title = { Text("شخصية من مشروع ثاني") }, text = {
        Column {
            Text("تنضاف بعظامها وحركتها جنب الموجودين، وتكدر تتراجع عنها.", fontSize = 12.sp)
            Spacer(Modifier.height(8.dp))
            val list = picks
            if (list == null || busy) Box(Modifier.fillMaxWidth().height(160.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            else LazyVerticalGrid(GridCells.Adaptive(104.dp), Modifier.heightIn(max = 420.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(list) { p ->
                    val bmp by produceState<Bitmap?>(null, p) { value = withContext(Dispatchers.IO) { runCatching { p.thumb() }.getOrNull() } }
                    Column(Modifier.clip(RoundedCornerShape(10.dp)).clickable {
                        busy = true
                        scope.launch {
                            val r = runCatching { val b = withContext(Dispatchers.IO) { p.bytes() }; st.project.addCharacter(b) }
                            busy = false
                            r.onSuccess { st.clearSelection(); st.message = "انضافت «${p.title}» للمشهد. من «حركات جاهزة» تختار منو يتحرك." }
                                .onFailure { st.message = "ما انضافت الشخصية: ${it.message}" }
                            onDismiss()
                        }
                    }, horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.fillMaxWidth().height(76.dp).background(Color.White, RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) {
                            bmp?.let { Image(it.asImageBitmap(), p.title, Modifier.fillMaxSize().padding(4.dp)) }
                        }
                        Text(p.title, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }, confirmButton = { TextButton(onDismiss, enabled = !busy) { Text("إغلاق") } })
}
