package io.github.andresfelipe077.droidsweep.core

import android.content.Context
import java.io.File
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Method
import org.json.JSONObject
import rikka.shizuku.Shizuku

/** The agent ran but reported an error (e.g. permission denied by the ROM). */
class AgentException(message: String) : Exception(message)

/** Shizuku is not reachable anymore (stopped, or the phone rebooted). */
class AgentUnavailableException(cause: Throwable) : Exception(cause)

/**
 * Runs `droidsweep-agent` (the Rust core, shipped as `libdroidsweep_agent.so`)
 * through Shizuku as the shell user, and decodes its JSON responses.
 *
 * All methods block: call them from a background thread.
 */
class Agent(context: Context) {

    private val binary = File(context.applicationInfo.nativeLibraryDir, "libdroidsweep_agent.so").absolutePath

    fun deviceInfo(): DeviceInfo = DeviceInfo.fromJson(call("info"))
    fun clearAppCache(): Long = call("clear-cache").toLong()
    fun cleanJunk(): Long = call("clean-junk").toLong()
    fun killBackground() { call("kill") }
    fun optimizeApps() { call("optimize") }
    fun animationScale(): String = call("anim-get")
    fun setAnimationScale(scale: String) { call("anim-set", scale) }
    fun installedBloat(): List<BloatApp> = BloatApp.listFromJson(call("bloat"))
    fun uninstall(packageName: String) { call("uninstall", packageName) }
    fun restore(packageName: String) { call("restore", packageName) }
    fun largeFiles(minMb: Int): List<LargeFile> = LargeFile.listFromJson(call("large", minMb.toString()))
    fun batteryReport(): BatteryReport = BatteryReport.fromJson(call("battery"))
    fun apps(): List<AppUsage> = AppUsage.listFromJson(call("apps"))
    fun setBackgroundRestricted(packageName: String, restricted: Boolean) {
        call("restrict", packageName, if (restricted) "on" else "off")
    }
    fun mediaFolders(days: Int): List<MediaFolder> = MediaFolder.listFromJson(call("media", days.toString()))
    /** Returns the bytes freed. */
    fun cleanMedia(path: String, days: Int): Long = call("media-clean", path, days.toString()).toLong()
    fun apkFiles(): List<StoredFile> = StoredFile.listFromJson(call("apks"))
    fun duplicates(): List<DuplicateGroup> = DuplicateGroup.listFromJson(call("dups"))
    fun appSizes(): List<AppSize> = AppSize.listFromJson(call("app-sizes"))
    /** Returns the bytes freed. */
    fun deleteFiles(paths: List<String>): Long = call("delete", *paths.toTypedArray()).toLong()

    fun wakeups(): List<Wakeups> = Wakeups.listFromJson(call("wakeups"))
    fun privacy(days: Int): List<SensorAccess> = SensorAccess.listFromJson(call("privacy", days.toString()))
    fun revoke(packageName: String, sensor: Sensor) { call("revoke", packageName, sensor.id) }
    fun refreshRate(): RefreshRate = RefreshRate.fromJson(call("refresh-get"))
    fun setRefreshRate(hz: Int) { call("refresh-set", hz.toString()) }
    /** Caches and junk only, for unattended runs. Returns KiB freed. */
    fun maintenance(): Long = call("maintenance").toLong()

    fun connectivity(): ConnectivityReport = ConnectivityReport.fromJson(call("net"))
    fun resetRadio() { call("net-reset") }
    /** [previous]: allowed-types bitmask to restore when turning LTE-only off. */
    fun setLteOnly(slot: Int, on: Boolean, previous: Long?) {
        call("net-lte", slot.toString(), if (on) "on" else "off", *listOfNotNull(previous?.toString()).toTypedArray())
    }
    fun setMobileData(on: Boolean) { call("net-data", if (on) "on" else "off") }
    /** null = no mobile data connection is up. */
    fun testMobileInternet(): Boolean? = call("net-test").let { if (it == "null") null else it.toBoolean() }

    fun dataUsage(days: Int): List<AppData> = AppData.listFromJson(call("data", days.toString()))
    fun setBackgroundDataBlocked(packageName: String, blocked: Boolean) {
        call("data-block", packageName, if (blocked) "on" else "off")
    }

    fun dnsStatus(): DnsStatus = DnsStatus.fromJson(call("dns-get"))
    /** [mode]: `off`, `auto` or a hostname. */
    fun setDns(mode: String) { call("dns-set", mode) }

    data class AppliedState(val restricted: Set<String>, val frozen: Set<String>, val installed: Set<String>)

    /** Packages currently restricted, frozen and installed (cheap compared to [apps]). */
    fun appliedState(): AppliedState {
        val json = JSONObject(call("state"))
        fun set(name: String) = json.getJSONArray(name).let { arr -> List(arr.length()) { arr.getString(it) }.toSet() }
        return AppliedState(set("restricted"), set("frozen"), set("installed"))
    }
        fun setFrozen(packageName: String, frozen: Boolean) {
        call("freeze", packageName, if (frozen) "on" else "off")
    }

    /** Runs one agent command and returns the `data` field as text (JSON for objects/arrays). */
    private fun call(vararg args: String): String {
        val output = execute(arrayOf(binary, *args))
        return parseResponse(output)
    }

    private fun execute(command: Array<String>): String {
        val process = try {
            newProcess.invoke(null, command, null, null) as Process
        } catch (e: InvocationTargetException) {
            throw AgentUnavailableException(e.targetException ?: e)
        } catch (e: IllegalStateException) {
            throw AgentUnavailableException(e)
        }
        return try {
            val stdout = process.inputStream.bufferedReader().use { it.readText() }
            val stderr = process.errorStream.bufferedReader().use { it.readText() }
            process.waitFor()
            stdout.ifBlank { throw AgentException(stderr.ifBlank { "sin respuesta del agente" }.trim()) }
        } finally {
            process.destroy()
        }
    }

    companion object {
        /**
         * `Shizuku.newProcess` is private since API 13 in favour of user services,
         * but user services fail to start on some ROMs (e.g. HyperOS 3 / Android 16),
         * while plain processes work everywhere.
         */
        private val newProcess: Method by lazy {
            Shizuku::class.java.getDeclaredMethod(
                "newProcess",
                Array<String>::class.java,
                Array<String>::class.java,
                String::class.java,
            ).apply { isAccessible = true }
        }

        /** Decodes `{"ok":true,"data":…}` / `{"ok":false,"error":"…"}`. */
        fun parseResponse(output: String): String {
            val json = JSONObject(output.trim().lineSequence().last())
            if (!json.getBoolean("ok")) throw AgentException(json.optString("error", "error desconocido"))
            return json.get("data").toString()
        }
    }
}
