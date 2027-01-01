package com.risha.studio.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.risha.studio.ui.*

/** وضع «أفقي»: عمود أدوات على اليسار (حسب الوضع: رسم، عظام، تحريك). */
@Composable
fun ProLeftColumn(st: WorkState) = ProColumn {
    when (st.mode) {
        Mode.Draw -> {
            ProTool(Ic.Wand, "تنظيف الرسومات", false, true, null) { st.cleanToolsOpen = true }
            Tool.entries.forEach { t -> ProTool(toolIcon(t), t.label, st.tool == t, true, null) { st.tool = t } }
        }
        Mode.Rig -> {
            ProTool(Ic.Plus, "إضافة عظمة", st.rigTool == RigTool.Add, true, null) { st.rigTool = RigTool.Add }
            ProTool(Ic.Move, "تحريك عظمة", st.rigTool == RigTool.Pose, true, null) { st.rigTool = RigTool.Pose }
        }
        Mode.Animate -> PoseMode.entries.forEach { m ->
            ProTool(when (m) { PoseMode.Rotate -> Ic.Rig; PoseMode.Ik -> Ic.Ik; PoseMode.Move -> Ic.Move }, m.label, st.poseMode == m, true, null) { st.poseMode = m }
        }
    }
}

/** وضع «أفقي»: عمود اللوحات على اليمين. */
@Composable
fun ProRightColumn(st: WorkState, panel: String?, toggle: (String) -> Unit, props: Boolean, onProps: () -> Unit) = ProColumn {
    ProTool(Ic.Panel, "الخصائص", props, true, null) { onProps() }
    ProTool(Ic.Settings, "أدوات متقدمة", false, true, null) { st.advancedOpen = true }
    ProTool(Ic.Layers, "الطبقات", panel == "layers", true, null) { toggle("layers") }
    ProTool(Ic.Palette, "الألوان", panel == "color", true, null) { toggle("color") }
    ProTool(Ic.Tree, "الهيكل", panel == "skeleton", true, null) { toggle("skeleton") }
    ProTool(Ic.Turn, "الاتجاهات", panel == "views", true, null) { toggle("views") }
    ProTool(Ic.Wind, "الفيزياء", panel == "fx", true, null) { toggle("fx") }
    ProTool(Ic.Music, "الصوت", panel == "audio", true, null) { toggle("audio") }
    ProTool(Ic.Frames, "المكتبة", panel == "library", true, null) { toggle("library") }
    ProTool(Ic.Layers, "ورقة التعريض", panel == "xsheet", true, null) { toggle("xsheet") }
    BoneButtons(st) { icon, label, on, click -> ProTool(icon, label, on, true, null) { click() } }
}

@Composable
private fun ProColumn(content: @Composable ColumnScope.() -> Unit) = DarkPanel {
    Column(Modifier.fillMaxHeight().background(Pro.Bar).border(1.dp, Pro.Line).verticalScroll(rememberScrollState()).padding(2.dp),
        horizontalAlignment = Alignment.CenterHorizontally, content = content)
}
