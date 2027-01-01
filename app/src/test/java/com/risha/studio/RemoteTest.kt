package com.risha.studio

import com.risha.studio.remote.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64

private fun keys(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
private fun seal(k: KeyPair, json: String): ByteArray {
    val s = Signature.getInstance("SHA256withECDSA").apply { initSign(k.private); update(json.toByteArray()) }
    return (Base64.getEncoder().encodeToString(s.sign()) + "\n" + json).toByteArray()
}
private fun pub(k: KeyPair) = Base64.getEncoder().encodeToString(k.public.encoded)

/** ريشة تقبل المحتوى الموقع بمفتاح الناشر بس، وما ترجع لنسخة أقدم. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class RemoteTest {
    private val ctx get() = org.robolectric.RuntimeEnvironment.getApplication()

    @Test fun onlyTheRightSignature() {
        val k = keys(); val json = """{"seq":5,"banners":[{"id":"a1","img_ar":{"path":"img/x.jpg","sha":"${"0".repeat(64)}"}},{"id":"bad","img_ar":{"path":"../x","sha":"${"0".repeat(64)}"}}],"sections":{"store":false,"learn":true}}"""
        val file = seal(k, json)
        assertTrue(Remote.accept(ctx, file, pub(k)))
        assertEquals(setOf("store"), Remote.content.hidden)
        assertNotNull(Remote.content.banners[0].ar)
        assertNull("مسار برا المجلدات المسموحة", Remote.content.banners[1].ar)
        assertFalse("مفتاح ثاني", Remote.accept(ctx, seal(keys(), json), pub(k)))
        assertFalse("محتوى متلاعب", Remote.accept(ctx, String(file).replace("\"seq\":5", "\"seq\":9").toByteArray(), pub(k)))
        assertFalse("بدون مفتاح ناشر", Remote.accept(ctx, file, ""))
        assertFalse("نسخة أقدم", Remote.accept(ctx, seal(k, """{"seq":4}"""), pub(k)))
        assertTrue(Remote.accept(ctx, seal(k, """{"seq":6}"""), pub(k)))
    }

    @Test fun schedule() {
        assertTrue(live(0, 0, 100)); assertTrue(live(50, 200, 100)); assertFalse(live(150, 0, 100)); assertFalse(live(0, 100, 100))
    }
}
