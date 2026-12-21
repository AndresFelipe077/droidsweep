package io.github.andresfelipe077.droidsweep.core

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.drawable.toBitmap
import java.util.concurrent.ConcurrentHashMap

/** Resolves app names and icons, including frozen (disabled) apps, with a small cache. */
class AppLabels(context: Context) {
    private val pm = context.packageManager
    private val labels = ConcurrentHashMap<String, String>()
    private val icons = ConcurrentHashMap<String, ImageBitmap>()

    fun label(packageName: String): String = labels.getOrPut(packageName) {
        info(packageName)?.let { pm.getApplicationLabel(it).toString() } ?: packageName
    }

    fun icon(packageName: String, sizePx: Int): ImageBitmap? = icons[packageName] ?: info(packageName)?.let {
        runCatching { pm.getApplicationIcon(it).toBitmap(sizePx, sizePx).asImageBitmap() }
            .getOrNull()
            ?.also { bitmap -> icons[packageName] = bitmap }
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
