package io.github.andresfelipe077.droidsweep.core

import android.annotation.SuppressLint
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

data class DeviceInfo(
    val manufacturer: String,
    val model: String,
    val android: String,
    val vendorOs: String,
    val storageTotalKb: Long,
    val storageUsedKb: Long,
    val storageFreeKb: Long,
    val memTotalKb: Long,
    val memAvailableKb: Long,
    val batteryPercent: Int?,
    val packages: Int,
    val userPackages: Int,
) {
    val storageUsedFraction: Float
        get() = if (storageTotalKb > 0) storageUsedKb.toFloat() / storageTotalKb else 0f

    companion object {
        fun fromJson(json: String): DeviceInfo = JSONObject(json).run {
            DeviceInfo(
                manufacturer = getString("manufacturer"),
                model = getString("model"),
                android = getString("android"),
                vendorOs = getString("vendorOs"),
                storageTotalKb = getLong("storageTotalKb"),
                storageUsedKb = getLong("storageUsedKb"),
                storageFreeKb = getLong("storageFreeKb"),
                memTotalKb = getLong("memTotalKb"),
                memAvailableKb = getLong("memAvailableKb"),
                batteryPercent = if (isNull("batteryPercent")) null else getInt("batteryPercent"),
                packages = getInt("packages"),
                userPackages = getInt("userPackages"),
            )
        }
    }
}

enum class BloatCategory { XIAOMI, THIRD_PARTY, OTHER_VENDOR, GOOGLE }

data class BloatApp(val packageName: String, val description: String, val category: BloatCategory) {
    companion object {
        fun listFromJson(json: String): List<BloatApp> = JSONArray(json).objects().map {
            BloatApp(
                packageName = it.getString("package"),
                description = it.getString("description"),
                category = BloatCategory.valueOf(it.getString("category").uppercase()),
            )
        }
    }
}

data class LargeFile(val sizeKb: Long, val path: String) {
    /** Path relative to shared storage; the core always reports `/sdcard/...` paths. */
    @SuppressLint("SdCardPath")
    val displayPath: String = path.removePrefix("/sdcard/")

    companion object {
        fun listFromJson(json: String): List<LargeFile> = JSONArray(json).objects().map {
            LargeFile(sizeKb = it.getLong("sizeKb"), path = it.getString("path"))
        }
    }
}

private fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }

/** Formats KiB like the CLI does (1024-based). */
fun humanKb(kb: Long, locale: Locale = Locale.getDefault()): String = when {
    kb >= 1024L * 1024 -> "%.2f GB".format(locale, kb / 1024.0 / 1024.0)
    kb >= 1024 -> "%.1f MB".format(locale, kb / 1024.0)
    else -> "$kb KB"
}
