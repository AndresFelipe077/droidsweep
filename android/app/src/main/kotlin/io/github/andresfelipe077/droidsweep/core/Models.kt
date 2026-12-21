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

data class StoredFile(val path: String, val sizeBytes: Long, val modified: Long) {
    /** Path relative to shared storage; the core always reports `/sdcard/...` paths. */
    @SuppressLint("SdCardPath")
    val displayPath: String = path.removePrefix("/sdcard/")

    companion object {
        fun fromJson(o: JSONObject) = StoredFile(o.getString("path"), o.getLong("sizeBytes"), o.getLong("modified"))
        fun listFromJson(json: String): List<StoredFile> = JSONArray(json).objects().map(::fromJson)
    }
}

data class MediaFolder(
    val app: String,
    val kind: String,
    val path: String,
    val sizeBytes: Long,
    val files: Int,
    val oldBytes: Long,
    val oldFiles: Int,
) {
    companion object {
        fun listFromJson(json: String): List<MediaFolder> = JSONArray(json).objects().map {
            MediaFolder(
                app = it.getString("app"),
                kind = it.getString("kind"),
                path = it.getString("path"),
                sizeBytes = it.getLong("sizeBytes"),
                files = it.getInt("files"),
                oldBytes = it.getLong("oldBytes"),
                oldFiles = it.getInt("oldFiles"),
            )
        }
    }
}

/** Identical files; `files[0]` is the copy worth keeping. */
data class DuplicateGroup(val sizeBytes: Long, val files: List<StoredFile>) {
    val wastedBytes: Long get() = sizeBytes * (files.size - 1)

    companion object {
        fun listFromJson(json: String): List<DuplicateGroup> = JSONArray(json).objects().map { o ->
            DuplicateGroup(o.getLong("sizeBytes"), o.getJSONArray("files").objects().map(StoredFile::fromJson))
        }
    }
}

data class AppSize(val packageName: String, val appBytes: Long, val dataBytes: Long, val cacheBytes: Long) {
    val totalBytes: Long get() = appBytes + dataBytes

    companion object {
        fun listFromJson(json: String): List<AppSize> = JSONArray(json).objects().map {
            AppSize(it.getString("package"), it.getLong("appBytes"), it.getLong("dataBytes"), it.getLong("cacheBytes"))
        }
    }
}

data class AppPower(val packageName: String, val totalMah: Double, val foregroundMah: Double, val backgroundMah: Double)

data class BatteryReport(
    val level: Int?,
    val temperatureC: Double?,
    val health: String,
    val voltageMv: Int?,
    val charging: Boolean,
    val capacityMah: Int?,
    val drainMah: Int?,
    val timeOnBattery: String,
    val apps: List<AppPower>,
) {
    companion object {
        fun fromJson(json: String): BatteryReport = JSONObject(json).run {
            BatteryReport(
                level = optIntOrNull("level"),
                temperatureC = if (isNull("temperatureC")) null else getDouble("temperatureC"),
                health = getString("health"),
                voltageMv = optIntOrNull("voltageMv"),
                charging = getBoolean("charging"),
                capacityMah = optIntOrNull("capacityMah"),
                drainMah = optIntOrNull("drainMah"),
                timeOnBattery = getString("timeOnBattery"),
                apps = getJSONArray("apps").objects().map {
                    AppPower(
                        packageName = it.getString("package"),
                        totalMah = it.getDouble("totalMah"),
                        foregroundMah = it.getDouble("foregroundMah"),
                        backgroundMah = it.getDouble("backgroundMah"),
                    )
                },
            )
        }
    }
}

/** A user-installed app with its usage, background state and consumption. */
data class AppUsage(
    val packageName: String,
    val daysSinceUse: Int?,
    val bucket: String,
    val restricted: Boolean,
    val frozen: Boolean,
    val protected: Boolean,
    val totalMah: Double,
    val backgroundMah: Double,
) {
    companion object {
        fun listFromJson(json: String): List<AppUsage> = JSONArray(json).objects().map {
            AppUsage(
                packageName = it.getString("package"),
                daysSinceUse = it.optIntOrNull("daysSinceUse"),
                bucket = it.getString("bucket"),
                restricted = it.getBoolean("restricted"),
                frozen = it.getBoolean("frozen"),
                protected = it.getBoolean("protected"),
                totalMah = it.getDouble("totalMah"),
                backgroundMah = it.getDouble("backgroundMah"),
            )
        }
    }
}

data class AppData(
    val packageName: String,
    val mobileBytes: Long,
    val mobileBackgroundBytes: Long,
    val wifiBytes: Long,
    val blocked: Boolean,
    val protected: Boolean,
) {
    companion object {
        fun listFromJson(json: String): List<AppData> = JSONArray(json).objects().map {
            AppData(
                packageName = it.getString("package"),
                mobileBytes = it.getLong("mobileBytes"),
                mobileBackgroundBytes = it.getLong("mobileBackgroundBytes"),
                wifiBytes = it.getLong("wifiBytes"),
                blocked = it.getBoolean("blocked"),
                protected = it.getBoolean("protected"),
            )
        }
    }
}

data class SimStatus(
    val slot: Int,
    val carrier: String,
    val dataSim: Boolean,
    val voiceRegistered: Boolean,
    val dataRegistered: Boolean,
    val voiceTech: String,
    val dataTech: String,
    val signalDbm: Int?,
    val signalTech: String,
    val lteSeen: Boolean,
    val allowedTypes: Long,
    val lteAllowed: Boolean,
    val lteOnly: Boolean,
)

data class ConnectivityReport(
    val sims: List<SimStatus>,
    val mobileDataOn: Boolean,
    val airplaneMode: Boolean,
    val apnName: String?,
    val apn: String?,
    val findings: List<String>,
) {
    companion object {
        fun fromJson(json: String): ConnectivityReport = JSONObject(json).run {
            val apnObj = optJSONObject("apn")
            ConnectivityReport(
                sims = getJSONArray("sims").objects().map {
                    SimStatus(
                        slot = it.getInt("slot"),
                        carrier = it.getString("carrier"),
                        dataSim = it.getBoolean("dataSim"),
                        voiceRegistered = it.getBoolean("voiceRegistered"),
                        dataRegistered = it.getBoolean("dataRegistered"),
                        voiceTech = it.getString("voiceTech"),
                        dataTech = it.getString("dataTech"),
                        signalDbm = it.optIntOrNull("signalDbm"),
                        signalTech = it.getString("signalTech"),
                        lteSeen = it.getBoolean("lteSeen"),
                        allowedTypes = it.getLong("allowedTypes"),
                        lteAllowed = it.getBoolean("lteAllowed"),
                        lteOnly = it.getBoolean("lteOnly"),
                    )
                },
                mobileDataOn = getBoolean("mobileDataOn"),
                airplaneMode = getBoolean("airplaneMode"),
                apnName = apnObj?.getString("name"),
                apn = apnObj?.getString("apn"),
                findings = getJSONArray("findings").let { a -> List(a.length()) { a.getString(it) } },
            )
        }
    }
}

data class Wakeups(val packageName: String, val wakeups: Long, val alarms: Long) {
    companion object {
        fun listFromJson(json: String): List<Wakeups> = JSONArray(json).objects().map {
            Wakeups(it.getString("package"), it.getLong("wakeups"), it.getLong("alarms"))
        }
    }
}

enum class Sensor(val id: String) {
    CAMERA("camera"),
    MICROPHONE("microphone"),
    LOCATION("location"),
}

data class SensorAccess(
    val packageName: String,
    val sensor: Sensor,
    val minutesAgo: Long,
    val background: Boolean,
    val allowed: Boolean,
    val protected: Boolean,
) {
    companion object {
        fun listFromJson(json: String): List<SensorAccess> = JSONArray(json).objects().mapNotNull { o ->
            val sensor = Sensor.entries.firstOrNull { it.id == o.getString("sensor") } ?: return@mapNotNull null
            SensorAccess(
                packageName = o.getString("package"),
                sensor = sensor,
                minutesAgo = o.getLong("minutesAgo"),
                background = o.getBoolean("background"),
                allowed = o.getBoolean("allowed"),
                protected = o.getBoolean("protected"),
            )
        }
    }
}

data class RefreshRate(val current: Int, val supported: List<Int>) {
    companion object {
        fun fromJson(json: String): RefreshRate = JSONObject(json).run {
            RefreshRate(getInt("current"), getJSONArray("supported").let { a -> List(a.length()) { a.getInt(it) } })
        }
    }
}

/** Private DNS setting: [mode] is `off`, `auto` or a hostname. */
data class DnsStatus(val mode: String, val providerId: String?, val description: String) {
    companion object {
        fun fromJson(json: String): DnsStatus = JSONObject(json).run {
            DnsStatus(
                mode = getString("mode"),
                providerId = if (isNull("provider")) null else getString("provider"),
                description = getString("description"),
            )
        }
    }
}

private fun JSONObject.optIntOrNull(name: String): Int? = if (isNull(name)) null else getInt(name)

private fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }

/** Formats KiB like the CLI does (1024-based). */
fun humanKb(kb: Long, locale: Locale = Locale.getDefault()): String = when {
    kb >= 1024L * 1024 -> "%.2f GB".format(locale, kb / 1024.0 / 1024.0)
    kb >= 1024 -> "%.1f MB".format(locale, kb / 1024.0)
    else -> "$kb KB"
}
