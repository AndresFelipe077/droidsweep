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
        versionCode = 2
        versionName = "0.2.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }

    // Release signing comes from the environment (CI secrets or a local keystore). Without it,
    // release builds use the debug key so they can be installed over a debug build for testing.
    val releaseKeystore = System.getenv("DROIDSWEEP_KEYSTORE")?.let(::file)?.takeIf { it.exists() }
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = releaseKeystore
                storePassword = System.getenv("DROIDSWEEP_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("DROIDSWEEP_KEY_ALIAS")
                keyPassword = System.getenv("DROIDSWEEP_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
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
        buildConfig = true
    }

    packaging {
        // droidsweep-agent is executed from nativeLibraryDir, so native libraries
        // must be extracted on install instead of staying inside the APK.
        jniLibs.useLegacyPackaging = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.directories.add(layout.buildDirectory.dir("rustJniLibs").get().asFile.path)
        }
    }
}

// ───────────── Rust agent (../agent) compiled with cargo-ndk ─────────────
// The agent is an executable, shipped as lib<name>.so so Android extracts it to
// nativeLibraryDir, where Shizuku can execute it as the shell user.

val repoRoot: File = rootDir.parentFile
val rustJniLibs = layout.buildDirectory.dir("rustJniLibs")
val abiTargets = mapOf(
    "arm64-v8a" to "aarch64-linux-android",
    "armeabi-v7a" to "armv7-linux-androideabi",
    "x86_64" to "x86_64-linux-android",
)

/** cargo from the default rustup location, or from PATH. */
fun findCargo(): String {
    val rustup = File(System.getProperty("user.home"), ".cargo/bin/cargo")
    return if (rustup.canExecute()) rustup.absolutePath else "cargo"
}

val buildRustAgent = tasks.register<Exec>("buildRustAgent") {
    group = "build"
    description = "Builds droidsweep-agent for every Android ABI with cargo-ndk."
    workingDir = repoRoot
    inputs.files(fileTree(repoRoot) { include("src/**", "agent/src/**", "Cargo.toml", "agent/Cargo.toml", "Cargo.lock") })
    outputs.files(abiTargets.values.map { File(repoRoot, "target/$it/release/droidsweep-agent") })
    val cargo = findCargo()
    environment("ANDROID_NDK_HOME", androidComponents.sdkComponents.ndkDirectory.get().asFile.absolutePath)
    environment("PATH", File(cargo).parent + File.pathSeparator + System.getenv("PATH"))
    commandLine(
        listOf(cargo, "ndk") +
            abiTargets.keys.flatMap { listOf("-t", it) } +
            listOf("--platform", "26", "build", "--release", "-p", "droidsweep-agent"),
    )
}

val copyRustAgent = tasks.register<Sync>("copyRustAgent") {
    group = "build"
    description = "Packages droidsweep-agent as libdroidsweep_agent.so for each ABI."
    dependsOn(buildRustAgent)
    into(rustJniLibs)
    abiTargets.forEach { (abi, target) ->
        from(File(repoRoot, "target/$target/release/droidsweep-agent")) {
            into(abi)
            rename { "libdroidsweep_agent.so" }
        }
    }
}

tasks.named("preBuild") { dependsOn(copyRustAgent) }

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
    // Applies the baseline profiles shipped by Compose so lists scroll smoothly from the first run.
    implementation(libs.androidx.profileinstaller)
    implementation(libs.androidx.work.runtime.ktx)
    debugImplementation(libs.androidx.compose.ui.tooling)
    testImplementation(libs.junit)
    // Real org.json for JVM unit tests (android.jar only ships stubs).
    testImplementation(libs.org.json)
}
