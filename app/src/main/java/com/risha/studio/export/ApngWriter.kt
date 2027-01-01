package com.risha.studio.export

import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.File
import java.util.zip.CRC32

/** يكتب APNG (PNG متحرك شفاف): كل إطار يجينا PNG عادي وناخذ بياناته المضغوطة. */
class ApngWriter(file: File, private val frames: Int, private val fps: Int) : AutoCloseable {
    private val out = DataOutputStream(file.outputStream().buffered())
    private var seq = 0
    private var written = 0

    private fun chunk(type: String, data: ByteArray) {
        val t = type.toByteArray(Charsets.US_ASCII)
        out.writeInt(data.size); out.write(t); out.write(data)
        out.writeInt(CRC32().apply { update(t); update(data) }.value.toInt())
    }

    private fun bytes(write: DataOutputStream.() -> Unit) = ByteArrayOutputStream().also { DataOutputStream(it).apply(write).flush() }.toByteArray()

    /** كل الإطارات لازم بنفس المقاس ونفس نوع الألوان. */
    fun frame(png: ByteArray) {
        check(written < frames) { "إطارات أكثر من المعلن" }
        var p = 8
        var header: ByteArray? = null
        val data = ByteArrayOutputStream()
        while (p + 8 <= png.size) {
            val len = ((png[p].toInt() and 255) shl 24) or ((png[p + 1].toInt() and 255) shl 16) or ((png[p + 2].toInt() and 255) shl 8) or (png[p + 3].toInt() and 255)
            val type = String(png, p + 4, 4, Charsets.US_ASCII)
            when (type) {
                "IHDR" -> header = png.copyOfRange(p + 8, p + 8 + len)
                "IDAT" -> data.write(png, p + 8, len)
            }
            p += 12 + len
        }
        val h = requireNotNull(header) { "PNG غير صالح" }
        if (written == 0) {
            out.write(byteArrayOf(-119, 80, 78, 71, 13, 10, 26, 10))
            chunk("IHDR", h)
            chunk("acTL", bytes { writeInt(frames); writeInt(0) })
        }
        chunk("fcTL", bytes {
            writeInt(seq++); write(h, 0, 8); writeInt(0); writeInt(0)
            writeShort(1); writeShort(fps.coerceIn(1, 65535))
            writeByte(0); writeByte(0) // نمسح ونرسم من جديد (الشفافية تبقى صحيحة)
        })
        if (written == 0) chunk("IDAT", data.toByteArray())
        else chunk("fdAT", bytes { writeInt(seq++); write(data.toByteArray()) })
        written++
    }

    override fun close() {
        if (written > 0) chunk("IEND", ByteArray(0))
        out.close()
    }
}
