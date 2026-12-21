import java.io.File

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "io.github.andresfelipe077.droidsweep"
    ndkVersion = "28.2.13676358"
    compileSdk {
        version = release(37) {
            minorApiLevel = 2
        }
    }

    defaultConfig {
        applicationId = "io.github.andresfelipe077.droidsweep"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }

    buildTypes {
        release {
            optimization {
                enable = true
            }
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        aidl = true
        buildConfig = true
    }

    packaging {
        // The Shizuku user service loads the Rust library with System.loadLibrary from
        // nativeLibraryDir, so native libraries must be extracted on install.
        jniLibs.useLegacyPackaging = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.directories.add(layout.buildDirectory.dir("rustJniLibs").get().asFile.path)
        }
    }
}

// ───────────── Rust core (../ffi) compiled with cargo-ndk ─────────────

val repoRoot: File = rootDir.parentFile
val rustJniLibs = layout.buildDirectory.dir("rustJniLibs")

/** cargo from PATH or from the default rustup location. */
fun findCargo(): String {
    val home = System.getProperty("user.home")
    val rustup = File(home, ".cargo/bin/cargo")
    return if (rustup.canExecute()) rustup.absolutePath else "cargo"
}

val buildRust = tasks.register<Exec>("buildRust") {
    group = "build"
    description = "Builds the droidsweep Rust core for Android with cargo-ndk."
    workingDir = repoRoot
    inputs.files(fileTree(repoRoot) { include("src/**", "ffi/src/**", "Cargo.toml", "ffi/Cargo.toml", "Cargo.lock") })
    outputs.dir(rustJniLibs)
    val cargo = findCargo()
    environment("ANDROID_NDK_HOME", androidComponents.sdkComponents.ndkDirectory.get().asFile.absolutePath)
    environment("PATH", File(cargo).parent + File.pathSeparator + System.getenv("PATH"))
    commandLine(
        cargo, "ndk",
        "-t", "arm64-v8a", "-t", "armeabi-v7a", "-t", "x86_64",
        "--platform", "26",
        "-o", rustJniLibs.get().asFile.absolutePath,
        "build", "--release", "-p", "droidsweep-ffi",
    )
}

tasks.named("preBuild") { dependsOn(buildRust) }

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.shizuku.api)
    implementation(libs.shizuku.provider)
    debugImplementation(libs.androidx.compose.ui.tooling)
    testImplementation(libs.junit)
}
