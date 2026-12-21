package io.github.andresfelipe077.droidsweep.data

import android.content.Context
import androidx.core.content.edit

/**
 * Background restrictions and freezes applied with droidsweep, so the app can
 * detect when the system reverted them (some ROMs do after updates) and reapply.
 */
class AppliedChangesStore(context: Context) {
    private val prefs = context.getSharedPreferences("applied_changes", Context.MODE_PRIVATE)

    val restricted: Set<String> get() = prefs.getStringSet(KEY_RESTRICTED, emptySet()).orEmpty()
    val frozen: Set<String> get() = prefs.getStringSet(KEY_FROZEN, emptySet()).orEmpty()

    fun setRestricted(packageName: String, restricted: Boolean) = update(KEY_RESTRICTED, packageName, restricted)

    fun setFrozen(packageName: String, frozen: Boolean) = update(KEY_FROZEN, packageName, frozen)

    /** Stops tracking the given packages (the user chose to keep the system's state). */
    fun forget(packages: Collection<String>) {
        prefs.edit {
            putStringSet(KEY_RESTRICTED, restricted - packages.toSet())
            putStringSet(KEY_FROZEN, frozen - packages.toSet())
        }
    }

    private fun update(key: String, packageName: String, add: Boolean) {
        val current = prefs.getStringSet(key, emptySet()).orEmpty()
        prefs.edit { putStringSet(key, if (add) current + packageName else current - packageName) }
    }

    private companion object {
        const val KEY_RESTRICTED = "restricted"
        const val KEY_FROZEN = "frozen"
    }
}

/** Changes droidsweep applied that are no longer in effect. */
data class LostChanges(val restricted: Set<String>, val frozen: Set<String>) {
    val count: Int get() = restricted.size + frozen.size
    val isEmpty: Boolean get() = count == 0

    companion object {
        /** [installed] filters out apps that were uninstalled since. */
        fun compute(
            store: AppliedChangesStore,
            currentRestricted: Set<String>,
            currentFrozen: Set<String>,
            installed: (String) -> Boolean,
        ) = LostChanges(
            restricted = (store.restricted - currentRestricted).filter(installed).toSet(),
            frozen = (store.frozen - currentFrozen).filter(installed).toSet(),
        )
    }
}
