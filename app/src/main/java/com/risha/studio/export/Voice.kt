package com.risha.studio.export

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.util.Locale

/** صوت يقرا الكلام المكتوب، من محرك النطق الموجود بالجهاز نفسه (بدون نت وبدون حساب). */
object Voice {
    enum class Tone(val label: String, val pitch: Float, val rate: Float) {
        Normal("عادي", 1f, 1f), Man("رجال", 0.78f, 0.95f), Woman("مرة", 1.18f, 1f), Kid("طفل", 1.55f, 1.08f), Old("عجوز", 0.7f, 0.78f)
    }

    /** الجهاز ما بيه صوت لهاللغة: ينحل بتنزيل الصوت من إعدادات النطق. */
    class NoVoice(message: String) : Exception(message)

    /** لغة الكلام من حروفه. */
    fun localeOf(text: String): Locale =
        if (text.any { it in '\u0600'..'\u06FF' }) Locale("ar") else Locale.ENGLISH

    /** يقرا النص ويرجع ملف WAV. */
    suspend fun synthesize(ctx: Context, text: String, tone: Tone): File {
        val ready = CompletableDeferred<Int>()
        val tts = withContext(Dispatchers.Main) { TextToSpeech(ctx.applicationContext) { ready.complete(it) } }
        try {
            if (withTimeoutOrNull(12_000) { ready.await() } != TextToSpeech.SUCCESS) throw NoVoice("محرك النطق بهالجهاز ما اشتغل. ثبّت «Speech Services by Google» وجرب مرة ثانية.")
            val loc = localeOf(text)
            if (tts.setLanguage(loc) < TextToSpeech.LANG_AVAILABLE) throw NoVoice(if (loc.language == "ar") "الصوت العربي مو منزّل بجهازك. دوس «تنزيل الصوت» واختار العربية." else "صوت هاللغة مو منزّل بجهازك.")
            if (text.length > TextToSpeech.getMaxSpeechInputLength()) throw IllegalArgumentException("الكلام طويل كلش، قسمه على مرتين")
            tts.setPitch(tone.pitch); tts.setSpeechRate(tone.rate)
            val out = File(ctx.cacheDir, "voice_${System.nanoTime()}.wav")
            val done = CompletableDeferred<Boolean>()
            tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(id: String?) {}
                override fun onDone(id: String?) { done.complete(true) }
                @Deprecated("قديم") override fun onError(id: String?) { done.complete(false) }
                override fun onError(id: String?, code: Int) { done.complete(false) }
            })
            if (tts.synthesizeToFile(text, Bundle(), out, "risha") != TextToSpeech.SUCCESS) throw NoVoice("محرك النطق رفض الكلام")
            val ok = withTimeoutOrNull(60_000) { done.await() } == true
            if (!ok || out.length() < 100) { out.delete(); throw NoVoice("ما طلع صوت. إذا الصوت العربي يحتاج نت، افتح النت أو نزّله من إعدادات النطق.") }
            return out
        } finally { runCatching { tts.shutdown() } }
    }

    /** يفتح تنزيل الأصوات، وإذا الجهاز ما يدعمه يفتح إعدادات النطق. */
    fun openInstall(ctx: Context) {
        for (a in listOf(TextToSpeech.Engine.ACTION_INSTALL_TTS_DATA, "com.android.settings.TTS_SETTINGS"))
            if (runCatching { ctx.startActivity(Intent(a).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isSuccess) return
    }
}
