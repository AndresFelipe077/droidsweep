package io.github.andresfelipe077.droidsweep.data

import android.content.Context
import androidx.core.content.edit

/** The user's own Private DNS before droidsweep replaced it (e.g. a family filter). */
class DnsStore(context: Context) {
    private val prefs = context.getSharedPreferences("dns", Context.MODE_PRIVATE)

    /** `off`, `auto` or a hostname; null if droidsweep never replaced anything. */
    var previous: String?
        get() = prefs.getString(KEY_PREVIOUS, null)
        set(value) = prefs.edit { putString(KEY_PREVIOUS, value) }

    private companion object {
        const val KEY_PREVIOUS = "previous"
    }
}
