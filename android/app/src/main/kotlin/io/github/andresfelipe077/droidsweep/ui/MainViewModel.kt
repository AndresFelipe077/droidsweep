package io.github.andresfelipe077.droidsweep.ui

import android.app.Application
import android.os.RemoteException
import androidx.annotation.StringRes
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.andresfelipe077.droidsweep.IDroidsweepService
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.BloatApp
import io.github.andresfelipe077.droidsweep.core.DeviceInfo
import io.github.andresfelipe077.droidsweep.core.LargeFile
import io.github.andresfelipe077.droidsweep.core.humanKb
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
    val shizuku: ShizukuState = ShizukuState.Connecting,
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
)

class MainViewModel(app: Application) : AndroidViewModel(app) {

    val connection = ShizukuConnection(app)
    private val removedStore = RemovedAppsStore(app)

    private val _state = MutableStateFlow(UiState(removed = removedStore.all()))
    val state: StateFlow<UiState> = _state.asStateFlow()

    init {
        connection.start()
        viewModelScope.launch {
            connection.state.collect { shizuku ->
                _state.update { it.copy(shizuku = shizuku) }
                if (shizuku is ShizukuState.Ready) refreshDevice()
            }
        }
    }

    override fun onCleared() {
        connection.stop()
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    fun refreshDevice() = run(R.string.busy_working, silent = true) { service ->
        val info = DeviceInfo.fromJson(service.deviceInfo())
        val scale = service.animationScale()
        _state.update { it.copy(device = info, animationScale = scale) }
        null
    }

    fun quickClean() = run(R.string.busy_cleaning) { service ->
        val freed = service.clearAppCache().coerceAtLeast(0) + service.cleanJunk().coerceAtLeast(0)
        service.killBackground()
        reloadDevice(service)
        string(R.string.result_cleaned, humanKb(freed))
    }

    fun optimize() = run(R.string.busy_optimizing) { service ->
        service.optimizeApps().ifEmpty { string(R.string.result_optimized) }
    }

    fun setAnimationScale(scale: String) = run(R.string.busy_working) { service ->
        val error = service.setAnimationScale(scale)
        _state.update { it.copy(animationScale = service.animationScale()) }
        error.ifEmpty { string(R.string.result_animations, "$scale×") }
    }

    fun scanBloat() = run(R.string.busy_scanning) { service ->
        val apps = BloatApp.listFromJson(service.installedBloat())
        _state.update { s -> s.copy(bloat = apps, selected = s.selected.filter { p -> apps.any { it.packageName == p } }.toSet()) }
        null
    }

    fun toggle(packageName: String) = _state.update {
        it.copy(selected = if (packageName in it.selected) it.selected - packageName else it.selected + packageName)
    }

    fun selectAll(select: Boolean) = _state.update { s ->
        s.copy(selected = if (select) s.bloat.orEmpty().map { it.packageName }.toSet() else emptySet())
    }

    fun removeSelected() = run(R.string.busy_working) { service ->
        val targets = _state.value.selected.toList()
        var ok = 0
        targets.forEach { pkg ->
            if (service.uninstall(pkg).isEmpty()) {
                removedStore.add(pkg)
                ok++
            }
        }
        val apps = BloatApp.listFromJson(service.installedBloat())
        _state.update { it.copy(bloat = apps, selected = emptySet(), removed = removedStore.all()) }
        reloadDevice(service)
        val failed = targets.size - ok
        if (failed == 0) string(R.string.result_removed, ok) else string(R.string.result_removed_partial, ok, failed)
    }

    fun restore(packageName: String) = run(R.string.busy_working) { service ->
        val error = service.restore(packageName)
        if (error.isEmpty()) {
            removedStore.remove(packageName)
            val apps = BloatApp.listFromJson(service.installedBloat())
            _state.update { it.copy(removed = removedStore.all(), bloat = apps) }
            string(R.string.result_restored, packageName)
        } else {
            string(R.string.error_generic, error)
        }
    }

    fun scanLargeFiles() = run(R.string.busy_scanning) { service ->
        _state.update { it.copy(largeFiles = LargeFile.listFromJson(service.largeFiles(100))) }
        null
    }

    // ───────────────────────── helpers ─────────────────────────

    private fun reloadDevice(service: IDroidsweepService) {
        val info = DeviceInfo.fromJson(service.deviceInfo())
        _state.update { it.copy(device = info) }
    }

    private fun string(@StringRes id: Int, vararg args: Any): String = getApplication<Application>().getString(id, *args)

    /**
     * Runs [block] on a background thread with the connected service.
     * [block] returns the message to show, or null for none. Only one task runs at a time.
     */
    private fun run(
        @StringRes busyText: Int,
        silent: Boolean = false,
        block: suspend (IDroidsweepService) -> String?,
    ) {
        val service = (_state.value.shizuku as? ShizukuState.Ready)?.service ?: return
        if (_state.value.busy != null) return
        viewModelScope.launch {
            if (!silent) _state.update { it.copy(busy = string(busyText)) }
            val message = withContext(Dispatchers.IO) {
                try {
                    block(service)
                } catch (e: RemoteException) {
                    connection.refresh()
                    string(R.string.error_connection)
                } catch (e: Exception) {
                    string(R.string.error_generic, e.message ?: e.javaClass.simpleName)
                }
            }
            _state.update { it.copy(busy = null, message = message ?: it.message) }
        }
    }
}
