package io.github.andresfelipe077.droidsweep.shizuku

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.IBinder
import io.github.andresfelipe077.droidsweep.BuildConfig
import io.github.andresfelipe077.droidsweep.IDroidsweepService
import io.github.andresfelipe077.droidsweep.service.DroidsweepUserService
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import rikka.shizuku.Shizuku

/** Where we are in the Shizuku setup. */
sealed interface ShizukuState {
    data object NotInstalled : ShizukuState
    data object NotRunning : ShizukuState
    data object Unsupported : ShizukuState
    data class PermissionRequired(val denied: Boolean) : ShizukuState
    data object Connecting : ShizukuState
    data class Ready(val service: IDroidsweepService) : ShizukuState
}

/**
 * Tracks Shizuku's state, asks for permission and binds [DroidsweepUserService].
 * Call [start] when the UI is created and [stop] when it is destroyed.
 */
class ShizukuConnection(private val context: Context) {

    private val _state = MutableStateFlow<ShizukuState>(ShizukuState.Connecting)
    val state: StateFlow<ShizukuState> = _state.asStateFlow()

    private var bound = false

    private val serviceArgs = Shizuku.UserServiceArgs(
        ComponentName(context.packageName, DroidsweepUserService::class.java.name),
    )
        .daemon(false)
        .processNameSuffix("core")
        .debuggable(BuildConfig.DEBUG)
        .version(BuildConfig.VERSION_CODE)

    private val serviceConnection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
            if (binder != null && binder.pingBinder()) {
                _state.value = ShizukuState.Ready(IDroidsweepService.Stub.asInterface(binder))
            }
        }

        override fun onServiceDisconnected(name: ComponentName?) {
            bound = false
            _state.value = ShizukuState.Connecting
            refresh()
        }
    }

    private val onBinderReceived = Shizuku.OnBinderReceivedListener { refresh() }
    private val onBinderDead = Shizuku.OnBinderDeadListener {
        bound = false
        _state.value = ShizukuState.NotRunning
    }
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
        if (bound && Shizuku.pingBinder()) {
            runCatching { Shizuku.unbindUserService(serviceArgs, serviceConnection, true) }
        }
        bound = false
    }

    /** Re-evaluates the state; binds the user service once everything is ready. */
    fun refresh() {
        _state.value = when {
            !isShizukuInstalled() -> ShizukuState.NotInstalled
            !Shizuku.pingBinder() -> ShizukuState.NotRunning
            Shizuku.isPreV11() -> ShizukuState.Unsupported
            Shizuku.checkSelfPermission() != PackageManager.PERMISSION_GRANTED ->
                ShizukuState.PermissionRequired(denied = Shizuku.shouldShowRequestPermissionRationale())
            _state.value is ShizukuState.Ready -> return
            else -> {
                if (!bound) {
                    bound = true
                    Shizuku.bindUserService(serviceArgs, serviceConnection)
                }
                ShizukuState.Connecting
            }
        }
    }

    fun requestPermission() = Shizuku.requestPermission(PERMISSION_REQUEST_CODE)

    fun shizukuLaunchIntent(): Intent? = context.packageManager.getLaunchIntentForPackage(SHIZUKU_PACKAGE)

    private fun isShizukuInstalled(): Boolean = try {
        context.packageManager.getPackageInfo(SHIZUKU_PACKAGE, 0)
        true
    } catch (_: PackageManager.NameNotFoundException) {
        // Shizuku can also be embedded in other managers (e.g. Sui); trust the binder then.
        Shizuku.pingBinder()
    }

    companion object {
        const val SHIZUKU_PACKAGE = "moe.shizuku.privileged.api"
        const val SHIZUKU_DOWNLOAD_URL = "https://shizuku.rikka.app/download/"
        private const val PERMISSION_REQUEST_CODE = 7701
    }
}
