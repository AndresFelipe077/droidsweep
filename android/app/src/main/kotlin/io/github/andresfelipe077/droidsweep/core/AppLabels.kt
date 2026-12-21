package io.github.andresfelipe077.droidsweep.core

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.drawable.toBitmap
import java.util.concurrent.ConcurrentHashMap

/**
 * Resolves app names and icons, including frozen (disabled) apps, with a cache.
 *
 * Loading an icon means a PackageManager call plus drawing it into a bitmap, which is
 * too slow for the main thread while scrolling: use [prefetch] off the main thread and
 * [cachedIcon] / [loadIcon] from the UI.
 */
class AppLabels(context: Context) {
    private val pm = context.packageManager

    /** Size of list icons in pixels (40 dp). */
    val iconSizePx: Int = (ICON_DP * context.resources.displayMetrics.density).toInt()
    private val labels = ConcurrentHashMap<String, String>()
    private val icons = ConcurrentHashMap<String, ImageBitmap>()

    fun label(packageName: String): String = labels.getOrPut(packageName) {
        info(packageName)?.let { pm.getApplicationLabel(it).toString() } ?: packageName
    }

    /** Icon if already loaded; never blocks. */
    fun cachedIcon(packageName: String): ImageBitmap? = icons[packageName]

    /** Loads (and caches) an icon. Slow: call it off the main thread. */
    fun loadIcon(packageName: String): ImageBitmap? = icons[packageName] ?: info(packageName)?.let {
        runCatching {
            val bitmap = pm.getApplicationIcon(it).toBitmap(iconSizePx, iconSizePx).asImageBitmap()
            bitmap.prepareToDraw() // upload to the GPU now instead of on the first frame that draws it
            bitmap
        }.getOrNull()?.also { bitmap -> icons[packageName] = bitmap }
    }

    /** Resolves names and icons ahead of time, so lists scroll without loading anything. */
    fun prefetch(packages: Iterable<String>) {
        packages.forEach {
            label(it)
            loadIcon(it)
        }
    }

    private companion object {
        const val ICON_DP = 40
    }

    private fun info(packageName: String): ApplicationInfo? = try {
        val flags = PackageManager.MATCH_DISABLED_COMPONENTS.toLong()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getApplicationInfo(packageName, PackageManager.ApplicationInfoFlags.of(flags))
        } else {
            @Suppress("DEPRECATION")
            pm.getApplicationInfo(packageName, flags.toInt())
        }
    } catch (_: PackageManager.NameNotFoundException) {
        null
    }
}
