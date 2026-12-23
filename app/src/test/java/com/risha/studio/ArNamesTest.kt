package com.risha.studio

import com.risha.studio.ui.ArNames
import org.junit.Assert.*
import org.junit.Test

class ArNamesTest {
    @Test fun englishBoneNamesBecomeArabic() {
        assertEquals("الذراع العلوي يسار", ArNames.ar("UpperArm_L"))
        assertEquals("الرأس", ArNames.ar("Head"))
        assertEquals("الرجل يمين", ArNames.ar("LegR"))
        assertEquals("عظمة 12", ArNames.ar("B12"))
        assertEquals("الرمشة", ArNames.ar("眨眼").trim())
        assertEquals("ميلو", ArNames.ar("Milo"))
        // العربي يبقى مثل ما هو
        assertEquals("الرأس", ArNames.ar("الرأس"))
        // ماكو حرف إنكليزي يبقى بالنتيجة
        listOf("Eye L blink", "mouth_open", "Arm R ctrl", "spine2", "LHand", "hair_back_01", "Shirt.Sleeve").forEach {
            val r = ArNames.ar(it)
            assertFalse("$it → $r", r.any { ch -> ch in 'a'..'z' || ch in 'A'..'Z' })
        }
    }
}
