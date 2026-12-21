package io.github.andresfelipe077.droidsweep;

/**
 * Runs inside the Shizuku user service (shell UID) and forwards every call
 * to the Rust core. Results follow the conventions of the ffi crate:
 * JSON for structured data, "" for success or an error message.
 */
interface IDroidsweepService {
    /** Reserved by Shizuku to stop the service. */
    void destroy() = 16777114;

    String deviceInfo() = 1;
    long clearAppCache() = 2;
    long cleanJunk() = 3;
    String killBackground() = 4;
    String optimizeApps() = 5;
    String animationScale() = 6;
    String setAnimationScale(String scale) = 7;
    String installedBloat() = 8;
    String uninstall(String packageName) = 9;
    String restore(String packageName) = 10;
    String largeFiles(int minMb) = 11;
    int uid() = 12;
}
