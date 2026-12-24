package com.risha.studio.perform

import android.content.Context
import android.graphics.Bitmap
import com.google.mediapipe.framework.image.BitmapImageBuilder
import com.google.mediapipe.tasks.core.BaseOptions
import com.google.mediapipe.tasks.vision.core.RunningMode
import com.google.mediapipe.tasks.vision.facelandmarker.FaceLandmarker
import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarker
import com.google.mediapipe.tasks.vision.poselandmarker.PoseLandmarker
import org.json.JSONArray
import org.json.JSONObject

/** قراءة من الكاميرا: الي ينرسل للمحرك، ونقاط الوجه حتى نرسمها فوگ صورتك. */
class Reading(val json: JSONObject, val face: FloatArray?, val body: FloatArray?, val hands: List<FloatArray> = emptyList())

/** يقرا الوجه (وإذا مطلوب الجسم) من صورة. كلشي بالجهاز، ولا صورة تطلع منه. */
class Tracker(ctx: Context, private val wantBody: Boolean, private val wantFace: Boolean = true, private val everyFrame: Boolean = false, wantHands: Boolean = false) : AutoCloseable {
    companion object {
        /** أندرويد 9 وفوگ، ومعالج ARM (المكتبة ما تدعم غيرهم). */
        val supported get() = android.os.Build.VERSION.SDK_INT >= 28 && android.os.Build.SUPPORTED_ABIS.any { it.startsWith("arm") }
        /** الأسماء الي يفهمها المحرك بس (الباقي ما نحمله). */
        private val USED = setOf("eyeBlinkLeft", "eyeBlinkRight", "jawOpen", "mouthClose", "mouthLowerDownLeft", "mouthLowerDownRight", "mouthSmileLeft", "mouthSmileRight",
            "mouthFrownLeft", "mouthFrownRight", "mouthShrugLower", "mouthStretchLeft", "mouthStretchRight", "mouthPucker", "mouthFunnel", "browInnerUp", "browOuterUpLeft",
            "browOuterUpRight", "browDownLeft", "browDownRight", "eyeLookOutLeft", "eyeLookOutRight", "eyeLookInLeft", "eyeLookInRight", "eyeLookUpLeft", "eyeLookUpRight",
            "eyeLookDownLeft", "eyeLookDownRight")
        fun r(v: Float) = Math.round(v * 10000.0) / 10000.0
    }

    private val face: FaceLandmarker? = if (!wantFace) null else FaceLandmarker.createFromOptions(ctx, FaceLandmarker.FaceLandmarkerOptions.builder()
        .setBaseOptions(BaseOptions.builder().setModelAssetBuffer(Model.Face.load(ctx)).build())
        .setRunningMode(RunningMode.VIDEO).setNumFaces(1).setOutputFaceBlendshapes(true).setOutputFacialTransformationMatrixes(true).build())
    private val pose: PoseLandmarker? = if (!wantBody) null else PoseLandmarker.createFromOptions(ctx, PoseLandmarker.PoseLandmarkerOptions.builder()
        .setBaseOptions(BaseOptions.builder().setModelAssetBuffer(Model.Pose.load(ctx)).build())
        .setRunningMode(RunningMode.VIDEO).setNumPoses(1).build())
    private val hand: HandLandmarker? = if (!wantHands || !wantBody) null else HandLandmarker.createFromOptions(ctx, HandLandmarker.HandLandmarkerOptions.builder()
        .setBaseOptions(BaseOptions.builder().setModelAssetBuffer(Model.Hand.load(ctx)).build())
        .setRunningMode(RunningMode.VIDEO).setNumHands(2).setMinHandDetectionConfidence(0.4f).build())
    private var handMs = 0f
    private var lastHands: List<FloatArray> = emptyList()
    private var stamp = 0L
    private var turn = 0
    private var turnH = 0
    /** الجسم بخيط وحده ويا الوجه سوه: الوقت وقت الأطول منهم، مو مجموعهم. */
    private val crew = if (pose != null && (face != null || hand != null)) java.util.concurrent.Executors.newFixedThreadPool(if (face != null && hand != null) 2 else 1) else null
    private var poseMs = 0f
    private var lastPose: JSONArray? = null
    private var lastBody: FloatArray? = null

    /** الصورة واقفة صح ومو معكوسة. */
    fun read(img: Bitmap, seconds: Float, ms: Long): Reading {
        stamp = maxOf(stamp + 1, ms)
        val mp = BitmapImageBuilder(img).build()
        val o = JSONObject().put("t", seconds.toDouble()).put("aspect", img.width.toDouble() / img.height)
        // جهاز ضعيف (الجسم ياخذ أكثر من 45 ملي): صورة إي وصورة لا، والمحرك ينعّم بيناتهم
        val due = pose != null && (everyFrame || poseMs < 45f || turn++ % 2 == 0)
        val at = stamp
        val look = { val t = android.os.SystemClock.elapsedRealtime(); val r = pose!!.detectForVideo(mp, at).landmarks().firstOrNull(); poseMs += (android.os.SystemClock.elapsedRealtime() - t - poseMs) * 0.2f; r }
        val job = if (due && crew != null) crew.submit(java.util.concurrent.Callable { look() }) else null
        // الأصابع تتغير أبطأ من الجسم: جهاز قوي كل صورتين، وضعيف كل أربعة
        val hands = if (hand != null && (everyFrame || turnH++ % (if (handMs < 35f) 2 else 4) == 0)) crew!!.submit(java.util.concurrent.Callable {
            val t = android.os.SystemClock.elapsedRealtime()
            val r = hand.detectForVideo(mp, at).landmarks().map { l -> FloatArray(l.size * 3).also { a -> l.forEachIndexed { i, q -> a[i * 3] = q.x(); a[i * 3 + 1] = q.y(); a[i * 3 + 2] = q.z() } } }
            handMs += (android.os.SystemClock.elapsedRealtime() - t - handMs) * 0.2f; r
        }) else null
        var pts: FloatArray? = null
        try {
            val f = face?.detectForVideo(mp, stamp)
            f?.faceBlendshapes()?.orElse(null)?.firstOrNull()?.let { list ->
                val s = JSONObject(); list.forEach { if (it.categoryName() in USED) s.put(it.categoryName(), r(it.score())) }
                o.put("shapes", s)
                f.facialTransformationMatrixes().orElse(null)?.firstOrNull()?.let { m -> o.put("head", JSONArray().apply { m.forEach { put(r(it)) } }) }
                f.faceLandmarks().firstOrNull()?.let { l -> pts = FloatArray(l.size * 2).also { a -> l.forEachIndexed { i, p -> a[i * 2] = p.x(); a[i * 2 + 1] = p.y() } } }
            }
        } finally {
            hands?.let { h -> lastHands = runCatching { h.get() }.getOrDefault(emptyList()) }
            // الصورة نعيد استعمالها، فما نطلع قبل ما يخلص منها خيط الجسم
            if (due) {
                val p = if (job != null) runCatching { job.get() }.getOrNull() else look()
                lastPose = p?.let { l -> JSONArray().apply { l.forEach { put(JSONArray().put(r(it.x())).put(r(it.y())).put(r(it.visibility().orElse(0f)))) } } }
                lastBody = p?.let { l -> FloatArray(l.size * 3).also { a -> l.forEachIndexed { i, q -> a[i * 3] = q.x(); a[i * 3 + 1] = q.y(); a[i * 3 + 2] = q.visibility().orElse(0f) } } }
            }
        }
        lastPose?.let { o.put("pose", it) }
        if (hand != null) o.put("hands", JSONArray().apply { lastHands.forEach { a -> put(JSONArray().apply { for (i in 0 until a.size / 3) put(JSONArray().put(r(a[i * 3])).put(r(a[i * 3 + 1])).put(r(a[i * 3 + 2]))) }) } })
        return Reading(o, pts, lastBody, lastHands)
    }

    override fun close() { crew?.shutdown(); runCatching { face?.close() }; runCatching { pose?.close() }; runCatching { hand?.close() } }
}
