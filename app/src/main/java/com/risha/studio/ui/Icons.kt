package com.risha.studio.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** أيقونات ريشة المرسومة يدوياً (خطوط دائرية الأطراف على شبكة 24×24) — بلا مكتبات أيقونات خارجية. */
enum class Ic { Brush, Pen, Pencil, Marker, Eraser, Layers, Palette, Undo, Redo, Share, Eyedropper, Zoom, Heart, Download, Play, Pause, Bone, Plus, Back, More, Eye, EyeOff, Lock, Unlock, Trash, Frames, Onion, Lasso, Select, Shapes, Fill, Search, Close, Check, Arrow, Move, Rig, Wand, Image, Film, Save, Up, Down, Link, Spark, Folder, Copy, Settings, Ik, Key, Stop, Line, Rect, Ellipse, Joystick, Tree, Turn, Character, Grid, MotionPath, Weights, Panel, Export, Wind, Music, Bucket, Iron, Magnet, Thick, Thin, Scissors, Finger, Hook, Nodes, Track, Viewer, Flip, FlipV, Gray, Speed, Clock, Symbol, Wave, Dash, Speak, Face, Camera, Video, Mic, LiveStage, LiveDraw, Minus, Basket, Home, Store, Learn, Card3, FlipStart, FlipEnd, Record, Paste, Blink, Chat, Bolt, TrimL, TrimR, Ripple, VolUp, VolDown, Mute, FadeIn, FadeOut, Front, Behind, Cursor, Curve, Brush2 }

@Composable
fun Icon(ic: Ic, tint: Color, size: Dp = 24.dp, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) { drawIc(ic, tint) }
}

fun DrawScope.drawIc(ic: Ic, c: Color) {
    val s = size.minDimension / 24f
    val st = Stroke(width = 2f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
    fun p(block: Path.() -> Unit) = Path().apply(block)
    fun o(x: Float, y: Float) = Offset(x * s, y * s)
    fun line(x0: Float, y0: Float, x1: Float, y1: Float) = drawLine(c, o(x0, y0), o(x1, y1), 2f * s, StrokeCap.Round)
    fun path(fill: Boolean = false, b: Path.() -> Unit) = drawPath(p { b() }.also { it.transformScale(s) }, c, style = if (fill) Fill else st)
    fun circle(x: Float, y: Float, r: Float, fill: Boolean = false) = drawCircle(c, r * s, o(x, y), style = if (fill) Fill else st)
    fun rect(x: Float, y: Float, w: Float, h: Float, r: Float = 2f) = drawRoundRect(c, o(x, y), Size(w * s, h * s), androidx.compose.ui.geometry.CornerRadius(r * s), style = st)
    when (ic) {
        Ic.Brush -> { path { moveTo(20f, 3f); lineTo(10f, 13f) }; path(true) { moveTo(9f, 13f); cubicTo(5f, 13f, 6f, 18f, 3f, 20f); cubicTo(8f, 21f, 12f, 19f, 11f, 15f); close() } }
        Ic.Pen -> { path { moveTo(4f, 20f); lineTo(5f, 15f); lineTo(16f, 4f); lineTo(20f, 8f); lineTo(9f, 19f); close(); moveTo(14f, 6f); lineTo(18f, 10f) } }
        Ic.Pencil -> { path { moveTo(4f, 20f); lineTo(5f, 15f); lineTo(15f, 5f); lineTo(19f, 9f); lineTo(9f, 19f); close(); moveTo(5f, 15f); lineTo(9f, 19f) } }
        Ic.Marker -> { path { moveTo(6f, 18f); lineTo(4f, 20f); moveTo(7f, 13f); lineTo(15f, 5f); lineTo(19f, 9f); lineTo(11f, 17f); close(); moveTo(7f, 13f); lineTo(6f, 18f); lineTo(11f, 17f) } }
        Ic.Eraser -> { path { moveTo(8f, 20f); lineTo(4f, 16f); lineTo(14f, 5f); lineTo(20f, 11f); lineTo(11f, 20f); close(); moveTo(9f, 10f); lineTo(15f, 16f); moveTo(11f, 20f); lineTo(20f, 20f) } }
        Ic.Layers -> { path { moveTo(12f, 3f); lineTo(21f, 8f); lineTo(12f, 13f); lineTo(3f, 8f); close() }; path { moveTo(3f, 12f); lineTo(12f, 17f); lineTo(21f, 12f) }; path { moveTo(3f, 16f); lineTo(12f, 21f); lineTo(21f, 16f) } }
        Ic.Palette -> { path { moveTo(12f, 3f); cubicTo(6f, 3f, 3f, 7f, 3f, 12f); cubicTo(3f, 17f, 7f, 21f, 12f, 21f); cubicTo(14f, 21f, 14f, 19f, 13f, 18f); cubicTo(12f, 16f, 13f, 15f, 15f, 15f); lineTo(17f, 15f); cubicTo(20f, 15f, 21f, 13f, 21f, 11f); cubicTo(21f, 6f, 17f, 3f, 12f, 3f) }; circle(8f, 11f, 1.3f, true); circle(11f, 7f, 1.3f, true); circle(16f, 8f, 1.3f, true) }
        Ic.Undo -> { path { moveTo(9f, 5f); lineTo(4f, 10f); lineTo(9f, 15f); moveTo(4f, 10f); lineTo(14f, 10f); cubicTo(18f, 10f, 20f, 13f, 20f, 15f); cubicTo(20f, 18f, 17f, 20f, 14f, 20f); lineTo(11f, 20f) } }
        Ic.Redo -> { path { moveTo(15f, 5f); lineTo(20f, 10f); lineTo(15f, 15f); moveTo(20f, 10f); lineTo(10f, 10f); cubicTo(6f, 10f, 4f, 13f, 4f, 15f); cubicTo(4f, 18f, 7f, 20f, 10f, 20f); lineTo(13f, 20f) } }
        Ic.Share -> { circle(18f, 5f, 2.5f); circle(6f, 12f, 2.5f); circle(18f, 19f, 2.5f); line(8.2f, 10.8f, 15.8f, 6.2f); line(8.2f, 13.2f, 15.8f, 17.8f) }
        Ic.Eyedropper -> { path { moveTo(4f, 20f); lineTo(5f, 16f); lineTo(13f, 8f); lineTo(16f, 11f); lineTo(8f, 19f); close(); moveTo(12f, 6f); lineTo(18f, 12f); moveTo(15f, 9f); lineTo(18f, 6f); cubicTo(19f, 5f, 20f, 5f, 20f, 6f); cubicTo(21f, 7f, 20f, 8f, 19f, 9f); lineTo(16f, 12f) } }
        Ic.Zoom, Ic.Search -> { circle(10.5f, 10.5f, 6.5f); line(15.5f, 15.5f, 20f, 20f); if (ic == Ic.Zoom) { line(8f, 10.5f, 13f, 10.5f); line(10.5f, 8f, 10.5f, 13f) } }
        Ic.Heart -> path(true) { moveTo(12f, 20f); cubicTo(4f, 14f, 3f, 11f, 3f, 8.5f); cubicTo(3f, 6f, 5f, 4f, 7.5f, 4f); cubicTo(9.5f, 4f, 11f, 5f, 12f, 7f); cubicTo(13f, 5f, 14.5f, 4f, 16.5f, 4f); cubicTo(19f, 4f, 21f, 6f, 21f, 8.5f); cubicTo(21f, 11f, 20f, 14f, 12f, 20f); close() }
        Ic.Download -> { line(12f, 4f, 12f, 15f); path { moveTo(7f, 10f); lineTo(12f, 15f); lineTo(17f, 10f) }; path { moveTo(4f, 16f); lineTo(4f, 20f); lineTo(20f, 20f); lineTo(20f, 16f) } }
        Ic.Play -> path(true) { moveTo(7f, 4.5f); lineTo(19.5f, 12f); lineTo(7f, 19.5f); close() }
        Ic.Pause -> { drawRoundRect(c, o(6f, 5f), Size(4f * s, 14f * s), androidx.compose.ui.geometry.CornerRadius(1.5f * s)); drawRoundRect(c, o(14f, 5f), Size(4f * s, 14f * s), androidx.compose.ui.geometry.CornerRadius(1.5f * s)) }
        Ic.Stop -> drawRoundRect(c, o(6f, 6f), Size(12f * s, 12f * s), androidx.compose.ui.geometry.CornerRadius(2f * s))
        Ic.Cursor -> path { moveTo(6f, 3f); lineTo(6f, 18f); lineTo(10f, 14.5f); lineTo(13f, 21f); lineTo(16f, 19.6f); lineTo(13.2f, 13.6f); lineTo(18.5f, 13.4f); close() }
        Ic.Curve -> { line(3f, 21f, 3f, 3f); line(3f, 21f, 21f, 21f); path { moveTo(5f, 17f); cubicTo(12f, 17f, 11f, 6f, 20f, 6f) }; circle(5f, 17f, 1.6f, true); circle(20f, 6f, 1.6f, true) }
        Ic.Brush2 -> { circle(12f, 12f, 8.5f); circle(12f, 12f, 4.5f); circle(12f, 12f, 1.5f, true) }
        Ic.Bone -> { circle(6f, 6f, 2.3f); circle(18f, 18f, 2.3f); line(7.6f, 7.6f, 16.4f, 16.4f) }
        Ic.Basket -> { path { moveTo(3.5f, 10f); lineTo(20.5f, 10f); lineTo(18.6f, 20f); lineTo(5.4f, 20f); close() }; path { moveTo(8f, 10f); lineTo(11f, 3.5f); moveTo(16f, 10f); lineTo(13f, 3.5f) }; line(9.5f, 13.5f, 9.8f, 16.8f); line(14.5f, 13.5f, 14.2f, 16.8f) }
        Ic.Home -> { path { moveTo(4f, 11f); lineTo(12f, 4f); lineTo(20f, 11f); moveTo(6f, 9.5f); lineTo(6f, 20f); lineTo(18f, 20f); lineTo(18f, 9.5f) }; circle(12f, 14f, 1.8f) }
        Ic.Store -> { path { moveTo(4f, 9f); lineTo(5.5f, 4f); lineTo(18.5f, 4f); lineTo(20f, 9f); cubicTo(20f, 12f, 16f, 12f, 16f, 9f); cubicTo(16f, 12f, 12f, 12f, 12f, 9f); cubicTo(12f, 12f, 8f, 12f, 8f, 9f); cubicTo(8f, 12f, 4f, 12f, 4f, 9f); moveTo(5.5f, 12f); lineTo(5.5f, 20f); lineTo(18.5f, 20f); lineTo(18.5f, 12f) } }
        Ic.Learn -> { rect(3f, 5f, 18f, 13f); path(true) { moveTo(10f, 8.5f); lineTo(15f, 11.5f); lineTo(10f, 14.5f); close() }; line(9f, 21f, 15f, 21f) }
        Ic.Card3 -> { rect(3f, 7f, 11f, 13f); path { moveTo(8f, 4f); lineTo(20f, 4f); lineTo(20f, 16f) } }
        Ic.FlipStart -> { line(6f, 6f, 6f, 18f); path { moveTo(17f, 6f); lineTo(10f, 12f); lineTo(17f, 18f) } }
        Ic.FlipEnd -> { line(18f, 6f, 18f, 18f); path { moveTo(7f, 6f); lineTo(14f, 12f); lineTo(7f, 18f) } }
        Ic.Minus -> line(5f, 12f, 19f, 12f)
        Ic.Plus -> { line(12f, 5f, 12f, 19f); line(5f, 12f, 19f, 12f) }
        Ic.Back -> if (Lang.english) path { moveTo(14f, 5f); lineTo(7f, 12f); lineTo(14f, 19f) } else path { moveTo(10f, 5f); lineTo(17f, 12f); lineTo(10f, 19f) } // RTL: السهم للخلف يشير لليمين
        Ic.Arrow -> { line(5f, 12f, 19f, 12f); path { moveTo(13f, 6f); lineTo(19f, 12f); lineTo(13f, 18f) } }
        Ic.More -> { circle(12f, 5f, 1.4f, true); circle(12f, 12f, 1.4f, true); circle(12f, 19f, 1.4f, true) }
        Ic.Eye, Ic.EyeOff -> { path { moveTo(2f, 12f); cubicTo(5f, 6f, 9f, 5f, 12f, 5f); cubicTo(15f, 5f, 19f, 6f, 22f, 12f); cubicTo(19f, 18f, 15f, 19f, 12f, 19f); cubicTo(9f, 19f, 5f, 18f, 2f, 12f) }; circle(12f, 12f, 3f); if (ic == Ic.EyeOff) line(4f, 4f, 20f, 20f) }
        Ic.Lock, Ic.Unlock -> { rect(5f, 11f, 14f, 10f); path { moveTo(8f, 11f); lineTo(8f, 8f); cubicTo(8f, 5f, 10f, 3f, 12f, 3f); cubicTo(14f, 3f, 16f, 5f, 16f, 8f); if (ic == Ic.Lock) lineTo(16f, 11f) } }
        Ic.Trash -> { line(4f, 6f, 20f, 6f); path { moveTo(6f, 6f); lineTo(7f, 20f); lineTo(17f, 20f); lineTo(18f, 6f); moveTo(9f, 6f); lineTo(9f, 3.5f); lineTo(15f, 3.5f); lineTo(15f, 6f) } }
        Ic.Frames, Ic.Film -> { rect(3f, 5f, 18f, 14f); line(7f, 5f, 7f, 19f); line(17f, 5f, 17f, 19f); if (ic == Ic.Film) path(true) { moveTo(10f, 9f); lineTo(14.5f, 12f); lineTo(10f, 15f); close() } }
        Ic.Onion -> { circle(9f, 12f, 6f); circle(15f, 12f, 6f) }
        Ic.Lasso -> { path { moveTo(12f, 15f); cubicTo(5f, 15f, 3f, 12f, 3f, 10f); cubicTo(3f, 6f, 7f, 4f, 12f, 4f); cubicTo(17f, 4f, 21f, 6f, 21f, 10f); cubicTo(21f, 13f, 17f, 15f, 12f, 15f); moveTo(8f, 14f); cubicTo(6f, 16f, 7f, 20f, 10f, 20f) } }
        Ic.Select, Ic.Move -> { path(ic == Ic.Select) { moveTo(5f, 3f); lineTo(19f, 11f); lineTo(12f, 13f); lineTo(9f, 20f); close() } }
        Ic.Shapes -> { circle(8f, 8f, 4.5f); rect(12f, 12f, 9f, 9f); }
        Ic.Line -> line(5f, 19f, 19f, 5f)
        Ic.Rect -> rect(4f, 6f, 16f, 12f)
        Ic.Ellipse -> drawOval(c, o(3f, 6f), Size(18f * s, 12f * s), style = st)
        Ic.Speak -> { path { moveTo(4f, 5f); lineTo(20f, 5f); lineTo(20f, 16f); lineTo(12f, 16f); lineTo(7f, 20.5f); lineTo(7f, 16f); lineTo(4f, 16f); close() }; line(8f, 9f, 16f, 9f); line(8f, 12f, 13f, 12f) }
        Ic.Video -> { path { moveTo(3f, 6f); lineTo(16f, 6f); lineTo(16f, 18f); lineTo(3f, 18f); close() }; path { moveTo(16f, 10.5f); lineTo(21f, 7.5f); lineTo(21f, 16.5f); lineTo(16f, 13.5f) } }
        Ic.Camera -> { path { moveTo(3f, 7.5f); lineTo(8f, 7.5f); lineTo(9.5f, 5f); lineTo(14.5f, 5f); lineTo(16f, 7.5f); lineTo(21f, 7.5f); lineTo(21f, 19f); lineTo(3f, 19f); close() }; circle(12f, 13f, 3.6f) }
        Ic.Mic -> { path { moveTo(9f, 6f); cubicTo(9f, 2.5f, 15f, 2.5f, 15f, 6f); lineTo(15f, 11.5f); cubicTo(15f, 15f, 9f, 15f, 9f, 11.5f); close() }; path { moveTo(6f, 11f); cubicTo(6f, 19f, 18f, 19f, 18f, 11f) }; line(12f, 17f, 12f, 21f); line(8.5f, 21f, 15.5f, 21f) }
        Ic.Face -> { circle(12f, 12f, 9f); circle(8.5f, 10f, 1.2f, true); circle(15.5f, 10f, 1.2f, true); path { moveTo(7.5f, 14.5f); cubicTo(9.5f, 18f, 14.5f, 18f, 16.5f, 14.5f) } }
        Ic.LiveStage -> { listOf(5f, 12f, 19f).forEach { x -> val y = if (x == 12f) 8f else 9.5f; circle(x, y, 1.9f, true); line(x, y + 3f, x, 15f); line(x - 2f, y + 5f, x + 2f, y + 5f) }; drawOval(c, o(2f, 15f), Size(20f * s, 5.5f * s), style = st) }
        Ic.LiveDraw -> { rect(3f, 4f, 13f, 13f); circle(9.5f, 9f, 2f); path { moveTo(5.5f, 15f); cubicTo(6f, 12f, 13f, 12f, 13.5f, 15f) }; path(true) { moveTo(21.5f, 9f); lineTo(14.5f, 17.5f); lineTo(13.5f, 21f); lineTo(16.8f, 19.6f); lineTo(23f, 11f); close() } }
        Ic.Joystick -> { circle(12f, 12f, 9f); circle(15f, 9f, 3f, true) }
        Ic.Tree -> { circle(12f, 4.5f, 2f); circle(5f, 19f, 2f); circle(12f, 19f, 2f); circle(19f, 19f, 2f); line(12f, 6.5f, 12f, 17f); line(12f, 11f, 5f, 17f); line(12f, 11f, 19f, 17f) }
        Ic.Turn -> { drawOval(c, o(3f, 8f), Size(18f * s, 8f * s), style = st); path { moveTo(16f, 5f); lineTo(19f, 8f); lineTo(16f, 11f) }; line(12f, 3f, 12f, 21f) }
        Ic.Character -> { circle(12f, 6f, 3f); path { moveTo(12f, 9f); lineTo(12f, 15f); moveTo(6f, 11f); lineTo(18f, 11f); moveTo(12f, 15f); lineTo(8f, 21f); moveTo(12f, 15f); lineTo(16f, 21f) } }
        Ic.Fill -> { path { moveTo(4f, 11f); lineTo(11f, 4f); lineTo(18f, 11f); lineTo(11f, 18f); close() }; path(true) { moveTo(20f, 14f); cubicTo(22f, 17f, 21f, 19f, 20f, 19f); cubicTo(19f, 19f, 18f, 17f, 20f, 14f) } }
        Ic.Close -> { line(6f, 6f, 18f, 18f); line(18f, 6f, 6f, 18f) }
        Ic.Check -> path { moveTo(5f, 12.5f); lineTo(10f, 17f); lineTo(19f, 7f) }
        Ic.Rig, Ic.Ik -> { circle(5f, 19f, 2f, true); circle(12f, 10f, 2f, true); circle(19f, 5f, 2f, true); line(5f, 19f, 12f, 10f); line(12f, 10f, 19f, 5f); if (ic == Ic.Ik) circle(19f, 5f, 4f) }
        Ic.Wand -> { line(4f, 20f, 15f, 9f); path(true) { moveTo(17f, 2f); lineTo(18f, 5f); lineTo(21f, 6f); lineTo(18f, 7f); lineTo(17f, 10f); lineTo(16f, 7f); lineTo(13f, 6f); lineTo(16f, 5f); close() } }
        Ic.Spark -> path(true) { moveTo(12f, 2f); lineTo(14f, 10f); lineTo(22f, 12f); lineTo(14f, 14f); lineTo(12f, 22f); lineTo(10f, 14f); lineTo(2f, 12f); lineTo(10f, 10f); close() }
        Ic.Image -> { rect(3f, 4f, 18f, 16f); circle(9f, 9.5f, 2f); path { moveTo(3f, 17f); lineTo(9f, 12f); lineTo(14f, 16f); lineTo(17f, 13f); lineTo(21f, 17f) } }
        Ic.Save -> { path { moveTo(5f, 4f); lineTo(16f, 4f); lineTo(20f, 8f); lineTo(20f, 20f); lineTo(4f, 20f); lineTo(4f, 4f) }; rect(8f, 13f, 8f, 7f, 1f) }
        Ic.Up -> path { moveTo(6f, 15f); lineTo(12f, 9f); lineTo(18f, 15f) }
        Ic.Down -> path { moveTo(6f, 9f); lineTo(12f, 15f); lineTo(18f, 9f) }
        Ic.Link -> { path { moveTo(10f, 14f); cubicTo(8f, 12f, 8f, 10f, 10f, 8f); lineTo(12f, 6f); cubicTo(14f, 4f, 17f, 4f, 18f, 6f); cubicTo(20f, 8f, 20f, 10f, 18f, 12f); lineTo(17f, 13f) }; path { moveTo(14f, 10f); cubicTo(16f, 12f, 16f, 14f, 14f, 16f); lineTo(12f, 18f); cubicTo(10f, 20f, 7f, 20f, 6f, 18f); cubicTo(4f, 16f, 4f, 14f, 6f, 12f); lineTo(7f, 11f) } }
        Ic.Folder -> path { moveTo(3f, 6f); lineTo(9f, 6f); lineTo(11f, 8f); lineTo(21f, 8f); lineTo(21f, 19f); lineTo(3f, 19f); close() }
        Ic.Copy -> { rect(8f, 8f, 12f, 12f); path { moveTo(16f, 8f); lineTo(16f, 4f); lineTo(4f, 4f); lineTo(4f, 16f); lineTo(8f, 16f) } }
        Ic.Settings -> { circle(12f, 12f, 3f); circle(12f, 12f, 8f) ; for (k in 0 until 8) { val a = Math.PI * k / 4; line(12f + 8f * Math.cos(a).toFloat(), 12f + 8f * Math.sin(a).toFloat(), 12f + 10.5f * Math.cos(a).toFloat(), 12f + 10.5f * Math.sin(a).toFloat()) } }
        Ic.Grid -> { rect(4f, 4f, 16f, 16f, 1f); line(9.3f, 4f, 9.3f, 20f); line(14.7f, 4f, 14.7f, 20f); line(4f, 9.3f, 20f, 9.3f); line(4f, 14.7f, 20f, 14.7f) }
        Ic.MotionPath -> { path { moveTo(4f, 18f); cubicTo(8f, 4f, 14f, 22f, 20f, 7f) }; circle(4f, 18f, 1.6f, true); circle(12f, 13f, 1.6f, true); circle(20f, 7f, 1.6f, true) }
        Ic.Weights -> { circle(7f, 7f, 2.2f); circle(17f, 17f, 2.2f); line(8.6f, 8.6f, 15.4f, 15.4f); path(true) { moveTo(14f, 4f); lineTo(20f, 4f); lineTo(20f, 10f); close() }; path(true) { moveTo(4f, 14f); lineTo(4f, 20f); lineTo(10f, 20f); close() } }
        Ic.Panel -> { rect(3f, 4f, 18f, 16f, 1.5f); line(14f, 4f, 14f, 20f); line(16.5f, 8f, 18.5f, 8f); line(16.5f, 11f, 18.5f, 11f) }
        Ic.Wind -> { path { moveTo(3f, 8f); lineTo(14f, 8f); cubicTo(18f, 8f, 18f, 3f, 14.5f, 3.5f) }; path { moveTo(3f, 12f); lineTo(19f, 12f); cubicTo(23f, 12f, 23f, 17f, 19.5f, 16.5f) }; line(3f, 16f, 12f, 16f); circle(16f, 20f, 1.2f, true) }
        Ic.Export -> { line(12f, 15f, 12f, 4f); path { moveTo(7f, 9f); lineTo(12f, 4f); lineTo(17f, 9f) }; path { moveTo(4f, 14f); lineTo(4f, 20f); lineTo(20f, 20f); lineTo(20f, 14f) } }
        Ic.Music -> { line(9f, 18f, 9f, 5f); line(19f, 16f, 19f, 3f); path { moveTo(9f, 5f); lineTo(19f, 3f) }; circle(6.5f, 18f, 2.5f, true); circle(16.5f, 16f, 2.5f, true) }
        Ic.Bucket -> { path { moveTo(5f, 11f); lineTo(12f, 4f); lineTo(19f, 11f); lineTo(12f, 18f); close() }; path { moveTo(19f, 13f); cubicTo(21f, 16f, 21f, 18f, 19.5f, 18.5f); cubicTo(18f, 18f, 18f, 16f, 19f, 13f) } }
        Ic.Iron -> { path { moveTo(4f, 17f); lineTo(20f, 17f); lineTo(18f, 10f); lineTo(9f, 10f); cubicTo(6f, 10f, 4f, 13f, 4f, 17f) }; line(11f, 10f, 13f, 6f); line(13f, 6f, 18f, 6f) }
        Ic.Magnet -> { path { moveTo(6f, 4f); lineTo(6f, 12f); cubicTo(6f, 20f, 18f, 20f, 18f, 12f); lineTo(18f, 4f) }; line(6f, 7f, 10f, 7f); line(14f, 7f, 18f, 7f); path { moveTo(10f, 4f); lineTo(10f, 12f); cubicTo(10f, 15f, 14f, 15f, 14f, 12f); lineTo(14f, 4f) } }
        Ic.Finger -> { path { moveTo(9f, 20f); lineTo(9f, 7f); cubicTo(9f, 4f, 13f, 4f, 13f, 7f); lineTo(13f, 12f); lineTo(16f, 12f); cubicTo(18f, 12f, 18f, 14f, 18f, 15f); lineTo(18f, 20f) }; path { moveTo(4f, 21f); cubicTo(7f, 19f, 11f, 22f, 20f, 21f) } }
        Ic.Hook -> { line(12f, 3f, 12f, 14f); path { moveTo(12f, 14f); cubicTo(12f, 21f, 4f, 21f, 5f, 15f) }; circle(12f, 4f, 1.5f, true) }
        Ic.Nodes -> { circle(5f, 7f, 2.5f); circle(19f, 7f, 2.5f); circle(12f, 18f, 2.5f); line(7.5f, 7f, 16.5f, 7f); line(17.5f, 9f, 13.5f, 16f) }
        Ic.Track -> { circle(12f, 12f, 3f); line(12f, 3f, 12f, 7f); line(12f, 17f, 12f, 21f); line(3f, 12f, 7f, 12f); line(17f, 12f, 21f, 12f) }
        Ic.Viewer -> { path { moveTo(3f, 12f); cubicTo(6f, 6f, 18f, 6f, 21f, 12f); cubicTo(18f, 18f, 6f, 18f, 3f, 12f) }; path(true) { moveTo(10f, 9.5f); lineTo(15f, 12f); lineTo(10f, 14.5f); close() } }
        Ic.Thick -> { path { moveTo(4f, 16f); cubicTo(8f, 6f, 16f, 6f, 20f, 16f) }; circle(12f, 10f, 3f, true) }
        Ic.Thin -> { path { moveTo(4f, 16f); cubicTo(8f, 6f, 16f, 6f, 20f, 16f) }; circle(12f, 10f, 1f, true) }
        Ic.Scissors -> { circle(6f, 17f, 2.6f, false); circle(18f, 17f, 2.6f, false); line(8f, 15.5f, 17f, 4f); line(16f, 15.5f, 7f, 4f) }
        Ic.Key -> path(true) { moveTo(12f, 3f); lineTo(20f, 12f); lineTo(12f, 21f); lineTo(4f, 12f); close() }
        Ic.FlipV -> { line(3f, 12f, 21f, 12f); path(true) { moveTo(6f, 10f); lineTo(18f, 3f); lineTo(18f, 10f); close() }; path { moveTo(6f, 14f); lineTo(18f, 21f); lineTo(18f, 14f); close() } }
        Ic.Flip -> { line(12f, 3f, 12f, 21f); path(true) { moveTo(10f, 6f); lineTo(3f, 18f); lineTo(10f, 18f); close() }; path { moveTo(14f, 6f); lineTo(21f, 18f); lineTo(14f, 18f); close() } }
        Ic.Gray -> { circle(12f, 12f, 8f); path(true) { moveTo(12f, 4f); cubicTo(16.5f, 4f, 20f, 7.5f, 20f, 12f); cubicTo(20f, 16.5f, 16.5f, 20f, 12f, 20f); close() } }
        Ic.Speed -> { line(3f, 6f, 13f, 6f); line(6f, 12f, 21f, 12f); line(3f, 18f, 15f, 18f) }
        Ic.Clock -> { circle(12f, 12f, 8.5f); path { moveTo(12f, 7f); lineTo(12f, 12f); lineTo(15.5f, 14f) } }
        Ic.Symbol -> { path { moveTo(4f, 4f); lineTo(20f, 4f); lineTo(20f, 20f); lineTo(4f, 20f); close() }; path(true) { moveTo(12f, 7f); lineTo(13.6f, 10.6f); lineTo(17f, 11f); lineTo(14.4f, 13.4f); lineTo(15f, 17f); lineTo(12f, 15.2f); lineTo(9f, 17f); lineTo(9.6f, 13.4f); lineTo(7f, 11f); lineTo(10.4f, 10.6f); close() } }
        Ic.Wave -> path { moveTo(3f, 12f); cubicTo(6f, 4f, 9f, 4f, 12f, 12f); cubicTo(15f, 20f, 18f, 20f, 21f, 12f) }
        Ic.Dash -> { line(3f, 12f, 7f, 12f); line(10f, 12f, 14f, 12f); line(17f, 12f, 21f, 12f) }
        Ic.Record -> { circle(12f, 12f, 8.5f); circle(12f, 12f, 4.5f, true) }
        Ic.Paste -> { rect(5f, 5f, 14f, 16f); rect(9f, 3f, 6f, 4f, 1f); line(8.5f, 12f, 15.5f, 12f); line(8.5f, 16f, 15.5f, 16f) }
        Ic.Blink -> { path { moveTo(3f, 10f); cubicTo(7f, 16f, 17f, 16f, 21f, 10f) }; line(6f, 13.5f, 4.5f, 17f); line(12f, 15f, 12f, 19f); line(18f, 13.5f, 19.5f, 17f) }
        Ic.Chat -> { path { moveTo(3f, 5f); lineTo(21f, 5f); lineTo(21f, 16f); lineTo(11f, 16f); lineTo(6f, 20f); lineTo(6f, 16f); lineTo(3f, 16f); close() }; line(7f, 9f, 17f, 9f); line(7f, 12f, 14f, 12f) }
        Ic.Bolt -> path { moveTo(13f, 3f); lineTo(5f, 14f); lineTo(11f, 14f); lineTo(10f, 21f); lineTo(19f, 10f); lineTo(13f, 10f); close() }
        Ic.TrimL -> { path { moveTo(10f, 4f); lineTo(6f, 4f); lineTo(6f, 20f); lineTo(10f, 20f) }; line(10f, 12f, 20f, 12f); path { moveTo(14f, 8f); lineTo(10f, 12f); lineTo(14f, 16f) } }
        Ic.TrimR -> { path { moveTo(14f, 4f); lineTo(18f, 4f); lineTo(18f, 20f); lineTo(14f, 20f) }; line(4f, 12f, 14f, 12f); path { moveTo(10f, 8f); lineTo(14f, 12f); lineTo(10f, 16f) } }
        Ic.Ripple -> { rect(3f, 7f, 6f, 10f, 1f); rect(15f, 7f, 6f, 10f, 1f); path { moveTo(14f, 3f); lineTo(10f, 3f); moveTo(12f, 1.5f); lineTo(10f, 3f); lineTo(12f, 4.5f) }; line(10.5f, 10.5f, 13.5f, 13.5f); line(13.5f, 10.5f, 10.5f, 13.5f) }
        Ic.VolUp, Ic.VolDown, Ic.Mute -> {
            path { moveTo(3f, 9f); lineTo(7f, 9f); lineTo(12f, 5f); lineTo(12f, 19f); lineTo(7f, 15f); lineTo(3f, 15f); close() }
            when (ic) {
                Ic.VolUp -> { line(15f, 12f, 21f, 12f); line(18f, 9f, 18f, 15f) }
                Ic.VolDown -> line(15f, 12f, 21f, 12f)
                else -> { line(15.5f, 9f, 21f, 15f); line(21f, 9f, 15.5f, 15f) }
            }
        }
        Ic.FadeIn -> { path { moveTo(3f, 19f); lineTo(21f, 5f); lineTo(21f, 19f); close() } }
        Ic.FadeOut -> { path { moveTo(3f, 5f); lineTo(21f, 19f); lineTo(3f, 19f); close() } }
        Ic.Front -> { rect(3f, 3f, 11f, 11f, 1f); drawRect(c, o(10f, 10f), Size(11f * s, 11f * s)) }
        Ic.Behind -> { drawRect(c, o(3f, 3f), Size(11f * s, 11f * s)); rect(10f, 10f, 11f, 11f, 1f) }
    }
}

private fun Path.transformScale(s: Float) {
    val m = androidx.compose.ui.graphics.Matrix()
    m.scale(s, s)
    transform(m)
}
