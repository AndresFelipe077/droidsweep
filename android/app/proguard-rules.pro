# JNI: Rust looks these methods up by name.
-keep class io.github.andresfelipe077.droidsweep.core.NativeCore { native <methods>; }
# Shizuku instantiates the user service by reflection.
-keep class io.github.andresfelipe077.droidsweep.service.DroidsweepUserService { <init>(...); }
