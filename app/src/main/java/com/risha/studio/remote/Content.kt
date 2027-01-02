package com.risha.studio.remote

import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyFactory
import java.security.Signature
import java.security.spec.X509EncodedKeySpec
import java.util.Base64

/**
 * المحتوى المنشور من تطبيق الأدمن: ملف واحد، أول سطر توقيع (ECDSA P-256) والباقي JSON.
 * بدون توقيع صحيح بمفتاح الناشر ما ينقبل شي، حتى لو أحد سيطر على المستودع.
 */
data class FileRef(val path: String, val sha: String)
data class Action(val type: String, val value: String)
data class Banner(val id: String, val on: Boolean, val ar: FileRef?, val en: FileRef?, val place: String, val freq: String, val start: Long, val end: Long, val action: Action)
data class Item(val id: String, val kind: String, val titleAr: String, val titleEn: String, val file: FileRef?, val name: String, val thumb: FileRef?, val url: String)
data class Occasion(val id: String, val titleAr: String, val titleEn: String, val start: Long, val end: Long, val color: String, val image: FileRef?, val action: Action)
data class Message(val on: Boolean, val block: Boolean, val minCode: Int, val latestCode: Int, val titleAr: String, val titleEn: String, val bodyAr: String, val bodyEn: String, val url: String)
data class Link(val titleAr: String, val titleEn: String, val url: String)
data class Content(
    val seq: Long = 0, val banners: List<Banner> = emptyList(), val update: Message? = null, val notice: Message? = null,
    val hidden: Set<String> = emptySet(), val links: List<Link> = emptyList(), val items: List<Item> = emptyList(), val occasions: List<Occasion> = emptyList()
)

fun live(start: Long, end: Long, now: Long) = (start <= 0 || now >= start) && (end <= 0 || now < end)

object Signed {
    const val MAX = 512 * 1024
    private val safePath = Regex("^(img|files)/[A-Za-z0-9_-]{1,80}\\.[A-Za-z0-9]{1,8}$")

    /** يرجع JSON إذا التوقيع صحيح بأي مفتاح من مفاتيح الناشر (سطر لكل مفتاح)، وإلا null. */
    fun verify(file: ByteArray, publicKey: String): ByteArray? = runCatching {
        val nl = file.indexOf('\n'.code.toByte())
        if (publicKey.isBlank() || nl <= 0 || file.size > MAX) return null
        val body = file.copyOfRange(nl + 1, file.size)
        val sig = Base64.getDecoder().decode(String(file, 0, nl, Charsets.US_ASCII).trim())
        val keys = publicKey.split('\n', ',', ' ').map { it.trim() }.filter { it.isNotEmpty() }
        for (k in keys) {
            val ok = runCatching {
                val key = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(Base64.getDecoder().decode(k)))
                val s = Signature.getInstance("SHA256withECDSA"); s.initVerify(key); s.update(body); s.verify(sig)
            }.getOrDefault(false)
            if (ok) return body
        }
        null
    }.getOrNull()

    private fun JSONObject.ref(k: String): FileRef? = optJSONObject(k)?.let { FileRef(it.optString("path"), it.optString("sha")) }?.takeIf { safePath.matches(it.path) && it.sha.length == 64 }
    private fun JSONObject.action() = optJSONObject("action").let { Action(it?.optString("type") ?: "none", it?.optString("value") ?: "") }
    private fun <T> JSONArray?.map(f: (JSONObject) -> T): List<T> = if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }.map(f)
    private fun msg(o: JSONObject?) = o?.let { Message(it.optBoolean("on"), it.optBoolean("block"), it.optInt("minCode"), it.optInt("latestCode"), it.optString("title_ar"), it.optString("title_en"), it.optString("body_ar"), it.optString("body_en"), it.optString("url")) }

    fun parse(json: ByteArray): Content {
        val o = JSONObject(String(json, Charsets.UTF_8))
        val sections = o.optJSONObject("sections")
        return Content(
            seq = o.optLong("seq"),
            banners = o.optJSONArray("banners").map { Banner(it.optString("id"), it.optBoolean("on", true), it.ref("img_ar"), it.ref("img_en"), it.optString("place", "popup"), it.optString("freq", "once"), it.optLong("start"), it.optLong("end"), it.action()) },
            update = msg(o.optJSONObject("update")), notice = msg(o.optJSONObject("notice")),
            hidden = sections?.keys()?.asSequence()?.filter { !sections.optBoolean(it, true) }?.toSet() ?: emptySet(),
            links = o.optJSONArray("links").map { Link(it.optString("title_ar"), it.optString("title_en"), it.optString("url")) }.filter { it.url.startsWith("https://") },
            items = o.optJSONArray("items").map { Item(it.optString("id"), it.optString("kind"), it.optString("title_ar"), it.optString("title_en"), it.ref("file"), it.optString("name"), it.ref("thumb"), it.optString("url")) },
            occasions = o.optJSONArray("occasions").map { Occasion(it.optString("id"), it.optString("title_ar"), it.optString("title_en"), it.optLong("start"), it.optLong("end"), it.optString("color"), it.ref("image"), it.action()) },
        )
    }
}
