package com.risha.studio

import com.risha.studio.engine.Project
import com.risha.studio.export.ExportJobs
import com.risha.studio.export.Format
import com.risha.studio.export.WebmAlpha
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ExportJobTest {
    @Test fun finishesOnACopyEvenAfterTheProjectIsClosed() {
        val ctx = org.robolectric.RuntimeEnvironment.getApplication()
        val p = Project.create("t", 320, 240, 12, 3, null)
        assertTrue(ExportJobs.start(ctx, p, Format.PngSeq, 0, 1f, true, null, false))
        p.close()
        val t = System.currentTimeMillis()
        while (ExportJobs.running && System.currentTimeMillis() - t < 60_000) Thread.sleep(50)
        val d = ExportJobs.done!!
        assertNull(d.error, d.error)
        assertEquals(3, java.util.zip.ZipFile(d.file).use { it.size() })
    }

    /** فيديو شفاف أطول من ٣٢ ثانية (حد وقت الكتلة): يتفك كامل وشفافيته موجودة. */
    @Test fun longTransparentWebmDecodesFully() {
        if (!File("/usr/bin/ffmpeg").canExecute()) return
        val dir = kotlin.io.path.createTempDirectory("webm").toFile()
        val w = 64; val h = 64; val fps = 10; val n = 400
        fun run(vararg a: String): String { val pr = ProcessBuilder(listOf("/usr/bin/ffmpeg", "-y", "-v", "error") + a).redirectErrorStream(true).start(); val log = pr.inputStream.bufferedReader().readText(); assertEquals(log, 0, pr.waitFor()); return log }
        fun ivf(name: String, src: String): List<WebmAlpha.Packet> {
            val out = File(dir, "$name.ivf")
            run("-f", "lavfi", "-i", "$src=s=${w}x$h:r=$fps", "-frames:v", "$n", "-pix_fmt", "yuv420p", "-c:v", "libvpx-vp9", "-g", "20", "-keyint_min", "20", "-auto-alt-ref", "0", "-lag-in-frames", "0", out.path)
            val d = ByteBuffer.wrap(out.readBytes()).order(ByteOrder.LITTLE_ENDIAN); d.position(32)
            return buildList { while (d.remaining() > 12) { val len = d.int; d.long; val x = ByteArray(len); d.get(x); add(WebmAlpha.Packet(x, size % 20 == 0)) } }
        }
        val c = ivf("c", "testsrc2"); val a = ivf("a", "testsrc"); assertEquals(n, c.size)
        val webm = File(dir, "l.webm")
        WebmAlpha.Writer(webm, w, h, fps, n).use { o -> for (i in 0 until n) o.add(c[i], a[i]) }
        val frames = File(dir, "f.raw")
        assertEquals("", run("-c:v", "libvpx-vp9", "-i", webm.path, "-f", "rawvideo", "-pix_fmt", "yuva420p", "-fps_mode", "passthrough", frames.path))
        assertEquals(n.toLong(), frames.length() / (w * h * 5 / 2))
        // قناة الشفافية مو كلها معتمة
        val last = frames.readBytes().takeLast(w * h)
        assertTrue(last.any { (it.toInt() and 255) < 200 })
    }
}
