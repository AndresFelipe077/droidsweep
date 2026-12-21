package io.github.andresfelipe077.droidsweep.service

import android.os.Process
import androidx.annotation.Keep
import io.github.andresfelipe077.droidsweep.IDroidsweepService
import io.github.andresfelipe077.droidsweep.core.NativeCore
import kotlin.system.exitProcess

/**
 * Shizuku user service: started by Shizuku in its own process with the shell UID
 * (or root), so every command the Rust core runs has `adb shell` privileges.
 *
 * Shizuku instantiates it by reflection through the no-arg constructor.
 */
@Keep
class DroidsweepUserService : IDroidsweepService.Stub() {

    override fun destroy() = exitProcess(0)

    override fun deviceInfo(): String = NativeCore.deviceInfo()
    override fun clearAppCache(): Long = NativeCore.clearAppCache()
    override fun cleanJunk(): Long = NativeCore.cleanJunk()
    override fun killBackground(): String = NativeCore.killBackground()
    override fun optimizeApps(): String = NativeCore.optimizeApps()
    override fun animationScale(): String = NativeCore.animationScale()
    override fun setAnimationScale(scale: String): String = NativeCore.setAnimationScale(scale)
    override fun installedBloat(): String = NativeCore.installedBloat()
    override fun uninstall(packageName: String): String = NativeCore.uninstall(packageName)
    override fun restore(packageName: String): String = NativeCore.restore(packageName)
    override fun largeFiles(minMb: Int): String = NativeCore.largeFiles(minMb)
    override fun uid(): Int = Process.myUid()
}
