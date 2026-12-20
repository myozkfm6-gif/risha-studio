package com.risha.studio.export

import android.graphics.Bitmap
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.OutputStream

/**
 * كاتب GIF متحرك بسيط: لوحة ألوان محلية لكل إطار (أكثر 255 لوناً شيوعاً بعد تقريب 5 بت؛ الرسم الكرتوني بألوان مسطحة
 * فتكفي)، وضغط LZW قياسي، وتكرار لا نهائي.
 */
class GifWriter(file: File, private val delayCs: Int) : AutoCloseable {
    private val out: OutputStream = BufferedOutputStream(FileOutputStream(file.also { it.parentFile?.mkdirs() }))
    private var first = true

    fun frame(b: Bitmap) {
        val w = b.width; val h = b.height
        val px = IntArray(w * h); b.getPixels(px, 0, w, 0, 0, w, h)
        // تقريب إلى 15 بت وعد الألوان
        val counts = HashMap<Int, Int>()
        for (i in px.indices) { val c = px[i]; val k = ((c shr 9) and 0x7C00) or ((c shr 6) and 0x3E0) or ((c shr 3) and 0x1F); px[i] = k; counts[k] = (counts[k] ?: 0) + 1 }
        val pal = counts.entries.sortedByDescending { it.value }.take(256).map { it.key }
        val index = HashMap<Int, Int>(); pal.forEachIndexed { i, k -> index[k] = i }
        val idx = ByteArray(px.size)
        for (i in px.indices) idx[i] = (index[px[i]] ?: nearest(px[i], pal).also { index[px[i]] = it }).toByte()

        if (first) {
            out.write("GIF89a".toByteArray()); le16(w); le16(h); out.write(0x70); out.write(0); out.write(0)
            out.write(byteArrayOf(0x21, 0xFF.toByte(), 0x0B)); out.write("NETSCAPE2.0".toByteArray()); out.write(byteArrayOf(3, 1, 0, 0, 0))
            first = false
        }
        out.write(byteArrayOf(0x21, 0xF9.toByte(), 4, 0)); le16(delayCs); out.write(0); out.write(0)
        out.write(0x2C); le16(0); le16(0); le16(w); le16(h); out.write(0x80 or 7)
        for (i in 0 until 256) { val k = pal.getOrElse(i) { 0 }; out.write(((k shr 10) and 31) * 255 / 31); out.write(((k shr 5) and 31) * 255 / 31); out.write((k and 31) * 255 / 31) }
        lzw(idx, 8)
    }

    private fun nearest(k: Int, pal: List<Int>): Int {
        var best = 0; var bd = Int.MAX_VALUE
        val r = (k shr 10) and 31; val g = (k shr 5) and 31; val b = k and 31
        pal.forEachIndexed { i, p -> val dr = r - ((p shr 10) and 31); val dg = g - ((p shr 5) and 31); val db = b - (p and 31); val d = dr * dr + dg * dg + db * db; if (d < bd) { bd = d; best = i } }
        return best
    }

    private fun le16(v: Int) { out.write(v and 255); out.write((v shr 8) and 255) }

    private fun lzw(data: ByteArray, minCode: Int) {
        out.write(minCode)
        val clear = 1 shl minCode; val eoi = clear + 1
        val block = ByteArray(255); var blen = 0
        var bitBuf = 0; var bitCnt = 0
        fun flushByte(b: Int) { block[blen++] = b.toByte(); if (blen == 255) { out.write(255); out.write(block, 0, 255); blen = 0 } }
        var codeSize = minCode + 1
        fun emit(code: Int) { bitBuf = bitBuf or (code shl bitCnt); bitCnt += codeSize; while (bitCnt >= 8) { flushByte(bitBuf and 255); bitBuf = bitBuf ushr 8; bitCnt -= 8 } }
        val dict = HashMap<Int, Int>(8192)
        var next = eoi + 1
        emit(clear)
        var prefix = data[0].toInt() and 255
        for (i in 1 until data.size) {
            val c = data[i].toInt() and 255
            val key = (prefix shl 8) or c
            val found = dict[key]
            if (found != null) { prefix = found; continue }
            emit(prefix)
            if (next < 4096) { dict[key] = next++; if (next > (1 shl codeSize) && codeSize < 12) codeSize++ }
            else { emit(clear); dict.clear(); next = eoi + 1; codeSize = minCode + 1 }
            prefix = c
        }
        emit(prefix); emit(eoi)
        if (bitCnt > 0) flushByte(bitBuf and 255)
        if (blen > 0) { out.write(blen); out.write(block, 0, blen) }
        out.write(0)
    }

    override fun close() { out.write(0x3B); out.close() }
}
