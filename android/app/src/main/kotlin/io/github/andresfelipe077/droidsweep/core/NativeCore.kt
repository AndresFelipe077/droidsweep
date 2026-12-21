package io.github.andresfelipe077.droidsweep.core

/**
 * JNI bindings to the Rust core (`ffi` crate, `libdroidsweep_ffi.so`).
 *
 * Only call this from [io.github.andresfelipe077.droidsweep.service.DroidsweepUserService]:
 * the commands need the shell UID that the Shizuku user service provides.
 */
object NativeCore {
    init {
        System.loadLibrary("droidsweep_ffi")
    }

    @JvmStatic external fun deviceInfo(): String
    @JvmStatic external fun clearAppCache(): Long
    @JvmStatic external fun cleanJunk(): Long
    @JvmStatic external fun killBackground(): String
    @JvmStatic external fun optimizeApps(): String
    @JvmStatic external fun animationScale(): String
    @JvmStatic external fun setAnimationScale(scale: String): String
    @JvmStatic external fun installedBloat(): String
    @JvmStatic external fun uninstall(packageName: String): String
    @JvmStatic external fun restore(packageName: String): String
    @JvmStatic external fun largeFiles(minMb: Int): String
}
