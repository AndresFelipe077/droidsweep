package io.github.andresfelipe077.droidsweep.shizuku

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import rikka.shizuku.Shizuku

/** Where we are in the Shizuku setup. */
sealed interface ShizukuState {
    data object Checking : ShizukuState
    data object NotInstalled : ShizukuState
    data object NotRunning : ShizukuState
    data object Unsupported : ShizukuState
    data class PermissionRequired(val denied: Boolean) : ShizukuState
    data object Ready : ShizukuState
}

/**
 * Tracks whether Shizuku is installed, running and has granted us permission.
 * Call [start] when the UI is created and [stop] when it is destroyed.
 */
class ShizukuConnection(private val context: Context) {

    private val _state = MutableStateFlow<ShizukuState>(ShizukuState.Checking)
    val state: StateFlow<ShizukuState> = _state.asStateFlow()

    private val onBinderReceived = Shizuku.OnBinderReceivedListener { refresh() }
    private val onBinderDead = Shizuku.OnBinderDeadListener { refresh() }
    private val onPermissionResult = Shizuku.OnRequestPermissionResultListener { code, _ ->
        if (code == PERMISSION_REQUEST_CODE) refresh()
    }

    fun start() {
        Shizuku.addBinderReceivedListenerSticky(onBinderReceived)
        Shizuku.addBinderDeadListener(onBinderDead)
        Shizuku.addRequestPermissionResultListener(onPermissionResult)
        refresh()
    }

    fun stop() {
        Shizuku.removeBinderReceivedListener(onBinderReceived)
        Shizuku.removeBinderDeadListener(onBinderDead)
        Shizuku.removeRequestPermissionResultListener(onPermissionResult)
    }

    fun refresh() {
        _state.value = when {
            !isShizukuInstalled() -> ShizukuState.NotInstalled
            !Shizuku.pingBinder() -> ShizukuState.NotRunning
            Shizuku.isPreV11() -> ShizukuState.Unsupported
            Shizuku.checkSelfPermission() != PackageManager.PERMISSION_GRANTED ->
                ShizukuState.PermissionRequired(denied = Shizuku.shouldShowRequestPermissionRationale())
            else -> ShizukuState.Ready
        }
    }

    fun requestPermission() = Shizuku.requestPermission(PERMISSION_REQUEST_CODE)

    fun shizukuLaunchIntent(): Intent? = context.packageManager.getLaunchIntentForPackage(SHIZUKU_PACKAGE)

    private fun isShizukuInstalled(): Boolean = try {
        context.packageManager.getPackageInfo(SHIZUKU_PACKAGE, 0)
        true
    } catch (_: PackageManager.NameNotFoundException) {
        // Shizuku can also be provided by other managers (e.g. Sui); trust the binder then.
        Shizuku.pingBinder()
    }

    companion object {
        const val SHIZUKU_PACKAGE = "moe.shizuku.privileged.api"
        const val SHIZUKU_DOWNLOAD_URL = "https://shizuku.rikka.app/download/"
        private const val PERMISSION_REQUEST_CODE = 7701
    }
}
