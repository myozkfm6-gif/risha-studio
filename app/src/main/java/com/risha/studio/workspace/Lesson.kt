package com.risha.studio.workspace

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.ui.*

/**
 * الدرس الأول: ست خطوات على مشروع حقيقي بيه شخصية بالعظام. الخطوة تكمل بس لما المستخدم يسويها فعلاً
 * (نقرا حالة المشروع نفسها: خطوط، مفاتيح، تشغيل). ماكو زر «التالي» يعبّر بدون شغل، بس «تخطّي» للي ما يريده.
 */
class Lesson(private val st: WorkState) {
    enum class Step(val title: String, val body: String, val target: String) {
        Play("شوف الشخصية تتحرك", "اضغط «تشغيل»، وبعدين «إيقاف».", "تشغيل"),
        Draw("ارسم أي شي", "أنت بوضع «رسم». اسحب إصبعك على اللوحة وارسم شمس أو خط.", "رسم"),
        Undo("تراجع عن الغلط", "اضغط «تراجع» وتنمسح آخر حركة سويتها. جرّبه.", "تراجع"),
        Bone("حرّك عظمة", "اضغط «تحريك»، واسحب إيد الشخصية أو راسها. الوضعية تتسجل لوحدها.", "تحريك"),
        Second("وضعية ثانية بوقت ثاني", "المس إطار أبعد بالشريط الجوه (٨ إطارات أو أكثر)، وحرّك نفس العظمة لمكان ثاني.", ""),
        Watch("شوف حركتك", "المحرك كمّل الحركة بين الوضعيتين. اضغط «تشغيل».", "تشغيل"),
        Done("صارت أول حركة إلك", "بعدها جرّب «حركات جاهزة»، أو «حرّكها بوجهك وجسمك»، أو «تصدير».", ""),
    }
    var step by mutableStateOf(Step.Play); private set
    var open by mutableStateOf(true)
    private var played = false; private var from = 0
    private var strokes = strokes(); private var pose = FloatArray(0); private var poseAt = -1; private var keyFrame = -1

    private fun strokes() = st.project.summary.layers.sumOf { l -> l.cells.sumOf { it.strokes } }
    /** العظام تغيّر مكانها بنفس الإطار = المستخدم حرّكها. (المفتاح ممكن يكون موجود من قبل، فعدد المفاتيح ما يكفي.) */
    private fun moved(): Boolean {
        val now = st.project.bones(st.frame.toFloat())
        val yes = poseAt == st.frame && !now.contentEquals(pose)
        pose = now; poseAt = st.frame
        return yes && st.mode == Mode.Animate && !st.playing
    }

    private fun go(s: Step) {
        step = s; played = false; from = st.frame; strokes = strokes(); poseAt = -1; moved()
        if (s == Step.Draw) { st.mode = Mode.Draw; st.tool = Tool.Brush }
        Coach.target = if (open) s.target.ifEmpty { null } else null
    }
    init { Coach.target = Step.Play.target }

    /** تنادى بعد أي تغيير بالمشروع أو التشغيل أو الإطار. */
    fun check() {
        if (!open || !st.project.isOpen) return
        when (step) {
            Step.Play -> if (st.playing) { played = true; Coach.target = "إيقاف" } else if (played) go(Step.Draw)
            Step.Draw -> { val n = strokes(); if (n > strokes) go(Step.Undo) else strokes = n }
            Step.Undo -> if (strokes() < strokes) go(Step.Bone)
            Step.Bone -> { if (st.mode == Mode.Animate) Coach.target = null; if (moved()) { keyFrame = st.frame; go(Step.Second) } }
            Step.Second -> if (moved() && kotlin.math.abs(st.frame - keyFrame) >= 8) go(Step.Watch)
            Step.Watch -> if (st.playing) played = true else if (played) go(Step.Done)
            Step.Done -> {}
        }
    }

    fun close(ctx: Context) { open = false; Coach.target = null; finish(ctx) }

    companion object {
        private var pending = false
        fun want() { pending = true }
        fun take(st: WorkState): Lesson? = if (pending) { pending = false; Lesson(st) } else null
        fun done(ctx: Context) = ctx.getSharedPreferences("risha", 0).getBoolean("lesson_done", false)
        fun finish(ctx: Context) = ctx.getSharedPreferences("risha", 0).edit().putBoolean("lesson_done", true).apply()
        fun again(ctx: Context) = ctx.getSharedPreferences("risha", 0).edit().putBoolean("lesson_done", false).apply()
        const val EXAMPLE = "fox.risha"

        /** مشروع الدرس: نسخة من الثعلب بأول 48 إطار، وفوگه طبقة فارغة للرسم. */
        fun prepare(p: com.risha.studio.engine.Project) {
            p.exec(com.risha.studio.engine.cmd("set_doc", "frames" to 48))
            WorkState(p).addLayer(); p.save()
        }
    }
}

@Composable
fun LessonCard(l: Lesson, st: WorkState, modifier: Modifier) {
    val ctx = LocalContext.current
    LaunchedEffect(st.project.revision, st.playing, st.frame, st.mode) { l.check() }
    DisposableEffect(l) { onDispose { Coach.target = null } }
    if (!l.open) return
    val n = l.step.ordinal; val last = l.step == Lesson.Step.Done
    Column(modifier.padding(8.dp).widthIn(max = 380.dp).shadow(10.dp, RoundedCornerShape(16.dp)).clip(RoundedCornerShape(16.dp)).background(Brand.Surface)
        .border(1.5.dp, Brand.SunnyOrange, RoundedCornerShape(16.dp)).padding(horizontal = 14.dp, vertical = 9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(if (last) Ic.Spark else Ic.Wand, Brand.SunnyOrange, 18.dp); Spacer(Modifier.width(6.dp))
            Text(l.step.title, fontWeight = FontWeight.ExtraBold, color = Brand.DeepPurple, fontSize = 15.sp, modifier = Modifier.weight(1f))
            Text(if (last) "تمام" else "تخطّي الدرس", color = Brand.VividPurple, fontWeight = FontWeight.Bold, fontSize = 12.sp,
                modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { l.close(ctx) }.padding(horizontal = 8.dp, vertical = 6.dp))
        }
        Text(l.step.body, color = Brand.Charcoal, fontSize = 13.sp, lineHeight = 19.sp)
        Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            repeat(6) { i -> Box(Modifier.width(if (i == n) 20.dp else 8.dp).height(5.dp).clip(CircleShape).background(if (i < n) Brand.VividPurple else if (i == n) Brand.SunnyOrange else Brand.Line)) }
        }
    }
}
