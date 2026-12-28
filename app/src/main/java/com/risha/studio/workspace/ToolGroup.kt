package com.risha.studio.workspace

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.*

/** أداة داخل قسم. */
class Act(val icon: Ic, val label: String, val selected: Boolean = false, val onClick: () -> Unit)

/** قسم أدوات متشابهة بأيقونة وحدة: تضغطها تطلع كلها شبكة، بدون سحب الشريط. */
@Composable
fun ToolGroup(icon: Ic, label: String, items: List<Act>, light: Boolean = false) {
    var open by remember { mutableStateOf(false) }
    Box {
        // بالطولي: زر الشريط الجانبي الفاتح، وبالعرضي: زر الأشرطة الداكنة
        if (light) ToolButton(icon, label, open || items.any { it.selected }) { open = true }
        else ProTool(icon, "$label ▾", selected = open || items.any { it.selected }) { open = true }
        DropdownMenu(open, { open = false }) {
            val per = 4
            Column(Modifier.padding(horizontal = 6.dp)) {
                items.chunked(per).forEach { row ->
                    Row {
                        row.forEach { a ->
                            Column(Modifier.width(82.dp).clip(RoundedCornerShape(10.dp)).background(if (a.selected) Brand.SoftPeach else androidx.compose.ui.graphics.Color.Transparent)
                                .semantics { contentDescription = tr(a.label) }.clickable { open = false; a.onClick() }.padding(vertical = 8.dp, horizontal = 2.dp),
                                horizontalAlignment = Alignment.CenterHorizontally) {
                                Icon(a.icon, Brand.DeepPurple, 22.dp)
                                Text(a.label, fontSize = 10.sp, lineHeight = 12.sp, color = Brand.DeepPurple, textAlign = TextAlign.Center, maxLines = 2)
                            }
                        }
                    }
                }
            }
        }
    }
}
