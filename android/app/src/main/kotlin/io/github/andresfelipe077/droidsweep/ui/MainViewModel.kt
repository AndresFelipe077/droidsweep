package io.github.andresfelipe077.droidsweep.ui

import android.app.Application
import androidx.annotation.StringRes
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.Agent
import io.github.andresfelipe077.droidsweep.core.AgentException
import io.github.andresfelipe077.droidsweep.core.AgentUnavailableException
import io.github.andresfelipe077.droidsweep.core.AppLabels
import io.github.andresfelipe077.droidsweep.core.AppUsage
import io.github.andresfelipe077.droidsweep.core.BatteryReport
import io.github.andresfelipe077.droidsweep.core.BloatApp
import io.github.andresfelipe077.droidsweep.core.AppData
import io.github.andresfelipe077.droidsweep.core.RefreshRate
import io.github.andresfelipe077.droidsweep.core.SensorAccess
import io.github.andresfelipe077.droidsweep.core.Wakeups
import io.github.andresfelipe077.droidsweep.maintenance.WeeklyMaintenance
import io.github.andresfelipe077.droidsweep.core.AppSize
import io.github.andresfelipe077.droidsweep.core.ConnectivityReport
import io.github.andresfelipe077.droidsweep.core.DuplicateGroup
import io.github.andresfelipe077.droidsweep.core.MediaFolder
import io.github.andresfelipe077.droidsweep.core.StoredFile
import io.github.andresfelipe077.droidsweep.core.DeviceInfo
import io.github.andresfelipe077.droidsweep.core.DnsStatus
import io.github.andresfelipe077.droidsweep.core.LargeFile
import io.github.andresfelipe077.droidsweep.core.humanKb
import io.github.andresfelipe077.droidsweep.data.AppliedChangesStore
import io.github.andresfelipe077.droidsweep.data.DnsStore
import io.github.andresfelipe077.droidsweep.data.LostChanges
import io.github.andresfelipe077.droidsweep.data.RemovedAppsStore
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuConnection
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class UiState(
    val shizuku: ShizukuState = ShizukuState.Checking,
    val device: DeviceInfo? = null,
    /** Text of the running task, or null when idle. */
    val busy: String? = null,
    /** One-shot message for the snackbar. */
    val message: String? = null,
    val animationScale: String = "",
    /** null = not scanned yet. */
    val bloat: List<BloatApp>? = null,
    val selected: Set<String> = emptySet(),
    val removed: List<String> = emptyList(),
    /** null = not scanned yet. */
    val largeFiles: List<LargeFile>? = null,
    /** Storage analysis; null = not scanned yet. */
    val media: List<MediaFolder>? = null,
    val mediaDays: Int = 90,
    val apks: List<StoredFile>? = null,
    val duplicates: List<DuplicateGroup>? = null,
    val appSizes: List<AppSize>? = null,
    /** null = not loaded yet. */
    val battery: BatteryReport? = null,
    /** null = not loaded yet. */
    val apps: List<AppUsage>? = null,
    val dns: DnsStatus? = null,
    val connectivity: ConnectivityReport? = null,
    val wakeups: List<Wakeups>? = null,
    /** Sensor accesses in the last 7 days; null = not loaded yet. */
    val privacy: List<SensorAccess>? = null,
    val refreshRate: RefreshRate? = null,
    val maintenanceEnabled: Boolean = false,
    /** Last weekly maintenance: (epoch millis, KiB freed). */
    val maintenanceLastRun: Pair<Long, Long>? = null,
    /** Data usage in the last 30 days; null = not loaded yet. */
    val data: List<AppData>? = null,
    /** The user's own DNS before droidsweep replaced it, if different from the current one. */
    val previousDns: String? = null,
    /** Restrictions/freezes applied with droidsweep that the system reverted. */
    val lostChanges: LostChanges? = null,
)

class MainViewModel(app: Application) : AndroidViewModel(app) {

    val connection = ShizukuConnection(app)
    private val removedStore = RemovedAppsStore(app)
    private val appliedStore = AppliedChangesStore(app)
    private val dnsStore = DnsStore(app)
    private val shellAgent = Agent(app)
    val labels = AppLabels(app)

    private val _state = MutableStateFlow(UiState(removed = removedStore.all()))
    val state: StateFlow<UiState> = _state.asStateFlow()

    init {
        connection.start()
        viewModelScope.launch {
            connection.state.collect { shizuku ->
                _state.update { it.copy(shizuku = shizuku) }
                if (shizuku is ShizukuState.Ready) {
                    refreshDevice()
                    checkAppliedChanges()
                }
            }
        }
    }

    override fun onCleared() {
        connection.stop()
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    fun refreshDevice() = run(R.string.busy_working, silent = true) { agent ->
        val info = agent.deviceInfo()
        val scale = agent.animationScale()
        val dns = agent.dnsStatus()
        val refresh = runCatching { agent.refreshRate() }.getOrNull()
        _state.update {
            it.copy(
                device = info,
                animationScale = scale,
                dns = dns,
                previousDns = previousDnsFor(dns),
                refreshRate = refresh,
                maintenanceEnabled = WeeklyMaintenance.isEnabled(getApplication()),
                maintenanceLastRun = WeeklyMaintenance.lastRun(getApplication()),
            )
        }
        null
    }

    fun quickClean() = run(R.string.busy_cleaning) { agent ->
        val freed = agent.clearAppCache() + agent.cleanJunk()
        agent.killBackground()
        reloadDevice(agent)
        string(R.string.result_cleaned, humanKb(freed))
    }

    fun optimize() = run(R.string.busy_optimizing) { agent ->
        agent.optimizeApps()
        string(R.string.result_optimized)
    }

    fun setAnimationScale(scale: String) = run(R.string.busy_working) { agent ->
        agent.setAnimationScale(scale)
        _state.update { it.copy(animationScale = agent.animationScale()) }
        string(R.string.result_animations, "$scale×")
    }

    fun scanBloat() = run(R.string.busy_scanning) { agent ->
        val apps = agent.installedBloat()
        _state.update { s -> s.copy(bloat = apps, selected = s.selected.filter { p -> apps.any { it.packageName == p } }.toSet()) }
        null
    }

    fun toggle(packageName: String) = _state.update {
        it.copy(selected = if (packageName in it.selected) it.selected - packageName else it.selected + packageName)
    }

    fun selectAll(select: Boolean) = _state.update { s ->
        s.copy(selected = if (select) s.bloat.orEmpty().map { it.packageName }.toSet() else emptySet())
    }

    fun removeSelected() = run(R.string.busy_working) { agent ->
        val targets = _state.value.selected.toList()
        var ok = 0
        targets.forEach { pkg ->
            val removed = try {
                agent.uninstall(pkg)
                true
            } catch (_: AgentException) {
                false
            }
            if (removed) {
                removedStore.add(pkg)
                ok++
            }
        }
        val apps = agent.installedBloat()
        _state.update { it.copy(bloat = apps, selected = emptySet(), removed = removedStore.all()) }
        reloadDevice(agent)
        val failed = targets.size - ok
        if (failed == 0) string(R.string.result_removed, ok) else string(R.string.result_removed_partial, ok, failed)
    }

    fun restore(packageName: String) = run(R.string.busy_working) { agent ->
        agent.restore(packageName)
        removedStore.remove(packageName)
        val apps = agent.installedBloat()
        _state.update { it.copy(removed = removedStore.all(), bloat = apps) }
        string(R.string.result_restored, packageName)
    }

    fun scanLargeFiles() = run(R.string.busy_scanning) { agent ->
        _state.update { it.copy(largeFiles = agent.largeFiles(100)) }
        null
    }

    fun analyzeStorage(days: Int = _state.value.mediaDays) = run(R.string.busy_scanning) { agent ->
        val media = agent.mediaFolders(days)
        val apks = agent.apkFiles()
        val sizes = agent.appSizes()
        labels.prefetch(sizes.take(15).map { it.packageName })
        _state.update { it.copy(media = media, mediaDays = days, apks = apks, appSizes = sizes) }
        null
    }

    fun cleanMedia(folder: MediaFolder) = run(R.string.busy_cleaning) { agent ->
        val days = _state.value.mediaDays
        val freed = agent.cleanMedia(folder.path, days)
        _state.update { it.copy(media = agent.mediaFolders(days), duplicates = null) }
        string(R.string.result_freed_bytes, size(freed))
    }

    fun scanDuplicates() = run(R.string.busy_scanning) { agent ->
        _state.update { it.copy(duplicates = agent.duplicates()) }
        null
    }

    fun deleteApk(file: StoredFile) = run(R.string.busy_cleaning) { agent ->
        val freed = agent.deleteFiles(listOf(file.path))
        _state.update { it.copy(apks = agent.apkFiles()) }
        string(R.string.result_freed_bytes, size(freed))
    }

    fun deleteDuplicateCopies(group: DuplicateGroup) = run(R.string.busy_cleaning) { agent ->
        val freed = agent.deleteFiles(group.files.drop(1).map { it.path })
        _state.update { s -> s.copy(duplicates = s.duplicates?.minus(group)) }
        string(R.string.result_freed_bytes, size(freed))
    }

    fun deleteLargeFile(file: LargeFile) = run(R.string.busy_cleaning) { agent ->
        val freed = agent.deleteFiles(listOf(file.path))
        _state.update { s -> s.copy(largeFiles = s.largeFiles?.minus(file), duplicates = null) }
        string(R.string.result_freed_bytes, size(freed))
    }

    private fun size(bytes: Long): String = android.text.format.Formatter.formatShortFileSize(getApplication(), bytes)

    fun loadEnergy() = run(R.string.busy_analyzing) { agent ->
        val report = agent.batteryReport()
        val apps = agent.apps()
        val wakeups = agent.wakeups()
        // Resolve names and icons off the main thread so the list scrolls without loading.
        labels.prefetch(apps.map { it.packageName } + wakeups.take(10).map { it.packageName })
        _state.update { it.copy(battery = report, apps = apps, wakeups = wakeups) }
        null
    }

    fun setBackgroundRestricted(packageName: String, restricted: Boolean) = run(R.string.busy_working) { agent ->
        agent.setBackgroundRestricted(packageName, restricted)
        appliedStore.setRestricted(packageName, restricted)
        _state.update { it.copy(apps = agent.apps()) }
        val text = if (restricted) R.string.result_restricted else R.string.result_unrestricted
        string(text, labels.label(packageName))
    }

    fun setFrozen(packageName: String, frozen: Boolean) = run(R.string.busy_working) { agent ->
        agent.setFrozen(packageName, frozen)
        appliedStore.setFrozen(packageName, frozen)
        _state.update { it.copy(apps = agent.apps()) }
        val text = if (frozen) R.string.result_frozen else R.string.result_unfrozen
        string(text, labels.label(packageName))
    }

    fun loadData() = run(R.string.busy_analyzing) { agent ->
        _state.update { it.copy(connectivity = agent.connectivity()) }
        val data = agent.dataUsage(DATA_DAYS)
        labels.prefetch(data.map { it.packageName })
        _state.update { it.copy(data = data) }
        null
    }

    /** Allowed network types before "LTE only", per SIM slot, to restore them exactly. */
    private val previousNetworkTypes = mutableMapOf<Int, Long>()

    fun refreshConnectivity() = run(R.string.busy_analyzing) { agent ->
        _state.update { it.copy(connectivity = agent.connectivity()) }
        null
    }

    fun resetRadio() = run(R.string.busy_network) { agent ->
        agent.resetRadio()
        Thread.sleep(RADIO_SETTLE_MS)
        _state.update { it.copy(connectivity = agent.connectivity()) }
        string(R.string.result_radio_reset)
    }

    fun setLteOnly(slot: Int, on: Boolean) = run(R.string.busy_network) { agent ->
        val sim = _state.value.connectivity?.sims?.firstOrNull { it.slot == slot }
        if (on && sim != null && !sim.lteOnly) previousNetworkTypes[slot] = sim.allowedTypes
        agent.setLteOnly(slot, on, if (on) null else previousNetworkTypes.remove(slot))
        Thread.sleep(RADIO_SETTLE_MS)
        _state.update { it.copy(connectivity = agent.connectivity()) }
        string(if (on) R.string.result_lte_only else R.string.result_lte_preferred)
    }

    fun setMobileData(on: Boolean) = run(R.string.busy_network) { agent ->
        agent.setMobileData(on)
        Thread.sleep(RADIO_SETTLE_MS)
        _state.update { it.copy(connectivity = agent.connectivity()) }
        null
    }

    fun testMobileInternet() = run(R.string.busy_network) { agent ->
        string(
            when (agent.testMobileInternet()) {
                null -> R.string.result_no_mobile_connection
                true -> R.string.result_internet_ok
                false -> R.string.result_internet_fail
            },
        )
    }

    fun setBackgroundDataBlocked(packageName: String, blocked: Boolean) = run(R.string.busy_working) { agent ->
        agent.setBackgroundDataBlocked(packageName, blocked)
        _state.update { it.copy(data = agent.dataUsage(DATA_DAYS)) }
        null
    }

    fun loadPrivacy() = run(R.string.busy_analyzing) { agent ->
        val list = agent.privacy(PRIVACY_DAYS)
        labels.prefetch(list.map { it.packageName }.distinct())
        _state.update { it.copy(privacy = list) }
        null
    }

    fun revoke(access: SensorAccess) = run(R.string.busy_working) { agent ->
        agent.revoke(access.packageName, access.sensor)
        _state.update { it.copy(privacy = agent.privacy(PRIVACY_DAYS)) }
        string(R.string.result_revoked, labels.label(access.packageName))
    }

    fun setRefreshRate(hz: Int) = run(R.string.busy_working) { agent ->
        agent.setRefreshRate(hz)
        _state.update { it.copy(refreshRate = agent.refreshRate()) }
        string(R.string.result_refresh, hz)
    }

    fun setMaintenance(enabled: Boolean) {
        WeeklyMaintenance.setEnabled(getApplication(), enabled)
        _state.update { it.copy(maintenanceEnabled = enabled) }
    }

    /** [mode]: `off`, `auto` or a hostname. */
    fun setDns(mode: String) = run(R.string.busy_working) { agent ->
        val before = agent.dnsStatus()
        // Remember the user's own resolver (e.g. a family filter) the first time we replace it.
        if (dnsStore.previous == null && before.providerId == null) dnsStore.previous = before.mode
        agent.setDns(mode)
        val now = agent.dnsStatus()
        _state.update { it.copy(dns = now, previousDns = previousDnsFor(now)) }
        string(R.string.result_dns, now.description)
    }

    private fun previousDnsFor(current: DnsStatus): String? = dnsStore.previous?.takeIf { it != current.mode }

    /** Detects restrictions/freezes that the system reverted (e.g. after an update). */
    private fun checkAppliedChanges() {
        if (appliedStore.restricted.isEmpty() && appliedStore.frozen.isEmpty()) return
        viewModelScope.launch {
            val lost = withContext(Dispatchers.IO) {
                runCatching {
                    val current = shellAgent.appliedState()
                    LostChanges.compute(appliedStore, current.restricted, current.frozen) { it in current.installed }
                }.getOrNull()
            }
            _state.update { it.copy(lostChanges = lost?.takeUnless { l -> l.isEmpty }) }
        }
    }

    fun reapplyLostChanges() = run(R.string.busy_working) { agent ->
        val lost = _state.value.lostChanges ?: return@run null
        var failed = 0
        lost.restricted.forEach { pkg -> runCatching { agent.setBackgroundRestricted(pkg, true) }.onFailure { failed++ } }
        lost.frozen.forEach { pkg -> runCatching { agent.setFrozen(pkg, true) }.onFailure { failed++ } }
        _state.update { it.copy(lostChanges = null, apps = null, battery = null) }
        if (failed == 0) string(R.string.result_reapplied, lost.count) else string(R.string.result_removed_partial, lost.count - failed, failed)
    }

    fun forgetLostChanges() {
        val lost = _state.value.lostChanges ?: return
        appliedStore.forget(lost.restricted + lost.frozen)
        _state.update { it.copy(lostChanges = null) }
    }

    // ───────────────────────── helpers ─────────────────────────

    private fun reloadDevice(agent: Agent) {
        val info = agent.deviceInfo()
        _state.update { it.copy(device = info) }
    }

    private fun string(@StringRes id: Int, vararg args: Any): String = getApplication<Application>().getString(id, *args)

    /**
     * Runs [block] on a background thread with the agent, once Shizuku is ready.
     * [block] returns the message to show, or null for none. Only one task runs at a time.
     */
    private fun run(
        @StringRes busyText: Int,
        silent: Boolean = false,
        block: suspend (Agent) -> String?,
    ) {
        if (_state.value.shizuku != ShizukuState.Ready || _state.value.busy != null) return
        viewModelScope.launch {
            if (!silent) _state.update { it.copy(busy = string(busyText)) }
            val message = withContext(Dispatchers.IO) {
                try {
                    block(shellAgent)
                } catch (e: AgentException) {
                    string(R.string.error_generic, e.message.orEmpty())
                } catch (_: AgentUnavailableException) {
                    withContext(Dispatchers.Main) { connection.refresh() }
                    string(R.string.error_connection)
                } catch (e: Exception) {
                    string(R.string.error_generic, e.message ?: e.javaClass.simpleName)
                }
            }
            _state.update { it.copy(busy = null, message = message ?: it.message) }
        }
    }
}

/** Period shown in the Data tab. */
const val DATA_DAYS = 30

/** Time for the modem to register again after a change. */
private const val RADIO_SETTLE_MS = 8_000L

/** Period of the privacy review. */
private const val PRIVACY_DAYS = 7
