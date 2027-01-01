package com.risha.studio

import com.risha.studio.workspace.TapGestures
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TapGesturesTest {
    @Test fun taps() {
        assertEquals(TapGestures.Tap.Undo, TapGestures.tap(2, 120, 3f, 16f))
        assertEquals(TapGestures.Tap.Redo, TapGestures.tap(3, 120, 3f, 16f))
        assertEquals(TapGestures.Tap.Play, TapGestures.tap(4, 120, 3f, 16f))
        assertNull(TapGestures.tap(1, 120, 0f, 16f))
        assertNull(TapGestures.tap(2, 500, 0f, 16f))
        assertNull(TapGestures.tap(2, 120, 40f, 16f))
    }

    @Test fun flipping() {
        val cells = listOf(12, 0, 4)
        assertEquals(12, TapGestures.flip(cells, 24, 5, 1))
        assertEquals(0, TapGestures.flip(cells, 24, 5, -1))
        assertEquals(12, TapGestures.flip(cells, 24, 5, 9))
        assertEquals(7, TapGestures.flip(emptyList(), 24, 5, 2))
        assertEquals(0, TapGestures.flip(listOf(3), 24, 5, -9))
    }
}
