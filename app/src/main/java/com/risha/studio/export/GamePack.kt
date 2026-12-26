package com.risha.studio.export

import android.graphics.Bitmap
import android.graphics.Canvas
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.math.ceil
import kotlin.math.sqrt

/**
 * حزمة محركات الألعاب: صورة وحدة بكل الإطارات، ووصفها بصيغتين معروفتين —
 * JSON مال TexturePacker (تقراه Phaser وPixiJS وCocos وغيرهم) وSpriteFrames مال Godot 4.
 */
object GamePack {
    fun write(p: Project, base: String, file: File, scale: Float, progress: (Float) -> Unit): String {
        val s = p.summary; val r = Renderer(); val n = s.frames
        val name = base.replace(Regex("[^A-Za-z0-9_-]"), "").ifBlank { "character" }
        val cols = ceil(sqrt(n.toDouble() * s.height / s.width)).toInt().coerceIn(1, n); val rows = (n + cols - 1) / cols
        // ٤٠٩٦ حد آمن لكل الموبايلات
        val fs = scale * minOf(1f, 4096f / (s.width * scale * cols), 4096f / (s.height * scale * rows))
        val w = maxOf(1, (s.width * fs).toInt()); val h = maxOf(1, (s.height * fs).toInt())
        val sheet = Bitmap.createBitmap(w * cols, h * rows, Bitmap.Config.ARGB_8888)
        try {
            val c = Canvas(sheet)
            for (i in 0 until n) { val b = r.renderFrame(p, i.toFloat(), fs, true); c.drawBitmap(b, null, android.graphics.Rect(i % cols * w, i / cols * h, (i % cols + 1) * w, (i / cols + 1) * h), null); b.recycle(); progress((i + 1f) / n * 0.95f) }
            ZipOutputStream(file.outputStream()).use { z ->
                fun put(f: String, b: ByteArray) { z.putNextEntry(ZipEntry(f)); z.write(b); z.closeEntry() }
                z.putNextEntry(ZipEntry("$name.png")); sheet.compress(Bitmap.CompressFormat.PNG, 100, z); z.closeEntry()
                put("$name.json", atlas(name, n, cols, w, h, sheet.width, sheet.height, s.fps).toString(1).toByteArray())
                put("$name.tres", godot(name, n, cols, w, h, s.fps).toByteArray())
                put("اقرأني.txt", readme(name, n, cols, rows, w, h, s.fps).toByteArray())
            }
        } finally { sheet.recycle() }
        return "$n إطار ${w}×$h بخلفية شفافة. بالملف: $name.png و$name.json و$name.tres وشرح بالعربي"
    }

    fun atlas(name: String, n: Int, cols: Int, w: Int, h: Int, sw: Int, sh: Int, fps: Int): JSONObject {
        val frames = JSONObject(); val order = JSONArray()
        for (i in 0 until n) {
            val k = "%s_%04d.png".format(java.util.Locale.ROOT, name, i); order.put(k)
            val at = JSONObject().put("x", i % cols * w).put("y", i / cols * h).put("w", w).put("h", h)
            frames.put(k, JSONObject().put("frame", at).put("rotated", false).put("trimmed", false)
                .put("spriteSourceSize", JSONObject().put("x", 0).put("y", 0).put("w", w).put("h", h)).put("sourceSize", JSONObject().put("w", w).put("h", h)))
        }
        return JSONObject().put("frames", frames).put("animations", JSONObject().put(name, order))
            .put("meta", JSONObject().put("app", "Risha Studio").put("version", "1.0").put("image", "$name.png").put("format", "RGBA8888")
                .put("size", JSONObject().put("w", sw).put("h", sh)).put("scale", "1").put("frameRate", fps))
    }

    fun godot(name: String, n: Int, cols: Int, w: Int, h: Int, fps: Int) = buildString {
        append("[gd_resource type=\"SpriteFrames\" load_steps=${n + 2} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"$name.png\" id=\"1\"]\n\n")
        for (i in 0 until n) append("[sub_resource type=\"AtlasTexture\" id=\"f$i\"]\natlas = ExtResource(\"1\")\nregion = Rect2(${i % cols * w}, ${i / cols * h}, $w, $h)\n\n")
        append("[resource]\nanimations = [{\n\"frames\": [")
        append((0 until n).joinToString(", ") { "{\n\"duration\": 1.0,\n\"texture\": SubResource(\"f$it\")\n}" })
        append("],\n\"loop\": true,\n\"name\": &\"$name\",\n\"speed\": $fps.0\n}]\n")
    }

    private fun readme(name: String, n: Int, cols: Int, rows: Int, w: Int, h: Int, fps: Int) = """
        ريشة — حزمة محركات الألعاب
        $n إطار، كل إطار ${w}×$h بكسل، شبكة ${cols}×$rows، السرعة $fps إطار بالثانية، الخلفية شفافة.

        Godot 4: انسخ $name.png و$name.tres سوه لمجلد المشروع، ضيف AnimatedSprite2D وحط $name.tres بخانة Sprite Frames.
        Unity: انسخ $name.png للمشروع، خلي Texture Type = Sprite وSprite Mode = Multiple، ومن Sprite Editor قطّعها Grid By Cell Size بحجم ${w}×$h، واختار كل القطع واسحبها للمشهد.
        Phaser 3: this.load.atlas('$name','$name.png','$name.json') وبعدها this.anims.create({ key:'$name', frames:this.anims.generateFrameNames('$name',{prefix:'${name}_',suffix:'.png',zeroPad:4,start:0,end:${n - 1}}), frameRate:$fps, repeat:-1 })
        PixiJS: PIXI.Assets.load('$name.json') وبعدها new PIXI.AnimatedSprite(sheet.animations['$name'])
        """.trimIndent()
}
