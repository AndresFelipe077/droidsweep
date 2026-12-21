package io.github.andresfelipe077.droidsweep.data

import android.content.Context
import androidx.core.content.edit

/** Packages removed with droidsweep, kept so the user can restore them. */
class RemovedAppsStore(context: Context) {
    private val prefs = context.getSharedPreferences("removed_apps", Context.MODE_PRIVATE)

    fun all(): List<String> = prefs.getStringSet(KEY, emptySet()).orEmpty().sorted()

    fun add(packageName: String) = update { it + packageName }

    fun remove(packageName: String) = update { it - packageName }

    private fun update(transform: (Set<String>) -> Set<String>) {
        val current = prefs.getStringSet(KEY, emptySet()).orEmpty()
        prefs.edit { putStringSet(KEY, transform(current)) }
    }

    private companion object {
        const val KEY = "packages"
    }
}
