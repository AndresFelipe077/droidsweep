package io.github.andresfelipe077.droidsweep

import io.github.andresfelipe077.droidsweep.core.humanKb
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class HumanKbTest {
    @Test
    fun formatsLikeTheCli() {
        assertEquals("512 KB", humanKb(512, Locale.ROOT))
        assertEquals("1.5 MB", humanKb(1536, Locale.ROOT))
        assertEquals("3.00 GB", humanKb(3L * 1024 * 1024, Locale.ROOT))
    }
}
