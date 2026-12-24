package com.risha.studio.perform

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder

/** المايك مباشر: كل 23 ملي ثانية قياس، والصوت نفسه ينحفظ وقت التسجيل. */
class Mic(private val session: PerformSession, private val alone: Boolean) {
    private val rate = 44100
    @Volatile private var on = true
    @Volatile var level = floatArrayOf(0f, 0.4f); private set
    val meter = VoiceMeter(rate)
    private var pcm = ShortArray(rate * 20); private var n = 0
    private var thread: Thread? = null
    @Volatile var error: String? = null; private set

    @SuppressLint("MissingPermission") // الإذن ينطلب بالشاشة قبل ما نوصل هنا
    fun start() {
        thread = Thread({
            val size = maxOf(AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), 8192)
            val r = runCatching { AudioRecord(MediaRecorder.AudioSource.MIC, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size) }.getOrNull()
            if (r == null || r.state != AudioRecord.STATE_INITIALIZED) { error = "ما اشتغل المايك (يمكن تطبيق ثاني ماخذه)"; r?.release(); return@Thread }
            try {
                r.startRecording()
                val b = ShortArray(1024); var was = false
                while (on) {
                    val k = r.read(b, 0, b.size); if (k <= 0) { if (k < 0) { error = "انقطع المايك"; break }; continue }
                    level = meter.feed(b, k)
                    if (!alone && meter.works) session.voice = level
                    val rec = session.recording
                    if (rec) {
                        if (!was) n = 0
                        if (n + k > pcm.size && pcm.size < rate * 600) pcm = pcm.copyOf(pcm.size * 2)
                        if (n + k <= pcm.size) { System.arraycopy(b, 0, pcm, n, k); n += k }
                    }
                    was = rec
                    if (alone) session.feed(org.json.JSONObject().put("t", session.now().toDouble()).put("voice", org.json.JSONArray().put(Tracker.r(level[0])).put(Tracker.r(level[1]))))
                }
            } finally { runCatching { r.stop() }; r.release() }
        }, "risha-mic").apply { start() }
    }

    fun stop() { on = false; session.voice = null; runCatching { thread?.join(800) } }
    /** الصوت المسجل. ينادى بعد [stop] أو بعد ما يوقف التسجيل. */
    fun take(): ByteArray? { val k = n; if (k < rate / 5) return null; val c = pcm.copyOf(k); VoiceMeter.loud(c, k); return VoiceMeter.wav(c, k, rate) }
}
