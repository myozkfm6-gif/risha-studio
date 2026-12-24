package com.risha.studio.agents

import android.content.Context
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * عميل فريق وكلاء ريشة على السيرفر.
 * - الربط برمز من بوت ريشة (/app): ‎risha-pair:…‎ فيه عنوان البوابة وبصمة شهادتها ورمز لمرة وحدة.
 * - الاتصال مثبّت ببصمة الشهادة (SHA-256)؛ إذا ما تطابق ينقطع.
 * - التطبيق ما يحمل أي مفتاح ذكاء اصطناعي؛ بس رمز جهاز يطلعه السيرفر بعد الربط ويتخزن بذاكرة التطبيق الخاصة.
 */
class AgentsClient(ctx: Context) {
    class AgentsError(msg: String) : Exception(msg)
    data class Line(val agent: String, val name: String, val text: String)
    data class Check(val id: String, val ok: Boolean, val note: String)
    data class TaskCheck(val id: String, val ok: Boolean, val checks: List<Check>)
    data class Job(val id: String, val status: String, val lines: List<Line>, val error: String,
                   val stage: String = "", val plan: List<String> = emptyList(), val checks: List<TaskCheck> = emptyList(), val paused: Boolean = false)

    private val prefs = ctx.getSharedPreferences("risha_agents", Context.MODE_PRIVATE)
    val paired get() = prefs.getString("token", null) != null && base != null
    private val base get() = prefs.getString("base", null)
    private val pin get() = prefs.getString("pin", null)

    fun unpair() = prefs.edit().clear().apply()

    /** يبدل رمز الربط برمز جهاز. يقبل النص كامل منسوخ من تيليجرام. */
    fun pair(text: String) {
        val blob = Regex("risha-pair:([A-Za-z0-9_-]+)").find(text)?.groupValues?.get(1)
            ?: throw AgentsError("ما لگيت رمز ربط. اكتب /app ببوت ريشة وانسخ الرمز كامل")
        val o = runCatching {
            JSONObject(String(android.util.Base64.decode(blob, android.util.Base64.URL_SAFE or android.util.Base64.NO_PADDING or android.util.Base64.NO_WRAP)))
        }.getOrElse { throw AgentsError("رمز الربط ناقص") }
        val link = o.optString("u"); val code = o.optString("c")
        val url = link.substringBefore("#").trimEnd('/')
        val p = Regex("sha256=([0-9a-f]{64})").find(link)?.groupValues?.get(1)
        if (code.isBlank() || !(url.startsWith("https://") && p != null || isLocal(url))) throw AgentsError("رمز الربط ناقص")
        val r = request("POST", "$url/pair", JSONObject().put("code", code).toString().toByteArray(), null, url, p)
        val tok = JSONObject(String(r)).optString("token")
        if (tok.isBlank()) throw AgentsError("السيرفر ما رجع رمز")
        prefs.edit().putString("base", url).putString("pin", p).putString("token", tok).apply()
    }

    fun submit(project: File, requestText: String): String {
        val body = JSONObject().put("request", requestText)
            .put("project_b64", android.util.Base64.encodeToString(project.readBytes(), android.util.Base64.NO_WRAP))
        return JSONObject(String(call("POST", "/v1/jobs", body.toString().toByteArray()))).getString("id")
    }

    fun job(id: String): Job {
        val o = JSONObject(String(call("GET", "/v1/jobs/$id", null)))
        val ls = o.optJSONArray("lines")
        val lines = (0 until (ls?.length() ?: 0)).map { i -> ls!!.getJSONObject(i).let { Line(it.optString("agent"), it.optString("name"), it.optString("text")) } }
        val pl = o.optJSONArray("plan")
        val ck = o.optJSONArray("checks")
        val checks = (0 until (ck?.length() ?: 0)).map { i ->
            val t = ck!!.getJSONObject(i); val cs = t.optJSONArray("checks")
            TaskCheck(t.optString("id"), t.optBoolean("ok"), (0 until (cs?.length() ?: 0)).map { j -> cs!!.getJSONObject(j).let { Check(it.optString("id"), it.optBoolean("ok"), it.optString("note")) } })
        }
        return Job(o.getString("id"), o.getString("status"), lines, o.optString("error"), o.optString("stage"),
            (0 until (pl?.length() ?: 0)).map { pl!!.getString(it) }, checks, o.optBoolean("paused"))
    }

    /** إيقاف مؤقت / إكمال / إلغاء: الوكلاء يوكفون بين المراحل (المشروع الأصلي ما يتغير بكل الحالات). */
    fun control(id: String, action: String) { call("POST", "/v1/jobs/$id/$action", "{}".toByteArray()) }

    /** آخر مهمة تنحفظ حتى إذا انسد التطبيق نرجع نتابعها. */
    var lastJob: Pair<String, String>?
        get() = prefs.getString("last_job", null)?.let { it.substringBefore('|') to it.substringAfter('|') }
        set(v) { prefs.edit().apply { if (v == null) remove("last_job") else putString("last_job", "${v.first}|${v.second}") }.apply() }

    fun result(id: String): ByteArray = call("GET", "/v1/jobs/$id/result", null)

    private fun call(method: String, path: String, body: ByteArray?): ByteArray {
        val b = base ?: throw AgentsError("التطبيق مو مربوط بفريق الوكلاء")
        return request(method, b + path, body, prefs.getString("token", null), b, pin)
    }

    private fun isLocal(url: String) = url.startsWith("http://127.0.0.1:") || url.startsWith("http://localhost:")

    private fun request(method: String, url: String, body: ByteArray?, token: String?, baseUrl: String, pin: String?): ByteArray {
        if (!url.startsWith("https://") && !isLocal(baseUrl)) throw AgentsError("الاتصال لازم يكون آمن (https)")
        val c = URL(url).openConnection() as HttpURLConnection
        if (c is javax.net.ssl.HttpsURLConnection) {
            val want = pin ?: throw AgentsError("ماكو بصمة شهادة للسيرفر")
            c.sslSocketFactory = pinned(want)
            c.hostnameVerifier = javax.net.ssl.HostnameVerifier { _, _ -> true }   // الهوية مثبتة بالبصمة نفسها
        }
        c.requestMethod = method; c.connectTimeout = 20_000; c.readTimeout = 180_000
        c.setRequestProperty("Content-Type", "application/json")
        token?.let { c.setRequestProperty("Authorization", "Bearer $it") }
        try {
            if (body != null) { c.doOutput = true; c.outputStream.use { it.write(body) } }
            val code = c.responseCode
            val bytes = (if (code < 400) c.inputStream else c.errorStream)?.use { it.readBytes() } ?: ByteArray(0)
            if (code == 401) { unpair(); throw AgentsError("انتهى الربط؛ اطلب رمز جديد بأمر /app بالبوت") }
            if (code >= 400) throw AgentsError(runCatching { JSONObject(String(bytes)).optString("error") }.getOrNull()?.ifBlank { null } ?: "السيرفر رد بخطأ $code")
            return bytes
        } catch (e: javax.net.ssl.SSLException) {
            throw AgentsError("شهادة السيرفر ما تطابق البصمة؛ لا تكمل وتأكد من رسالة البوت")
        } catch (e: java.net.SocketTimeoutException) {
            throw AgentsError("السيرفر ما رد بالوقت")
        } catch (e: java.io.IOException) {
            throw AgentsError("ما وصلت للسيرفر (${e.javaClass.simpleName})")
        } finally { c.disconnect() }
    }

    private fun pinned(pin: String): javax.net.ssl.SSLSocketFactory {
        val tm = object : javax.net.ssl.X509TrustManager {
            override fun checkClientTrusted(chain: Array<java.security.cert.X509Certificate>?, authType: String?) = throw java.security.cert.CertificateException("client")
            override fun checkServerTrusted(chain: Array<java.security.cert.X509Certificate>?, authType: String?) {
                val leaf = chain?.firstOrNull() ?: throw java.security.cert.CertificateException("no certificate")
                val got = java.security.MessageDigest.getInstance("SHA-256").digest(leaf.encoded).joinToString("") { "%02x".format(it) }
                if (got != pin) throw java.security.cert.CertificateException("pin mismatch")
            }
            override fun getAcceptedIssuers(): Array<java.security.cert.X509Certificate> = emptyArray()
        }
        return javax.net.ssl.SSLContext.getInstance("TLS").apply { init(null, arrayOf(tm), java.security.SecureRandom()) }.socketFactory
    }
}
