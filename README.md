# droidsweep

[![CI](https://github.com/AndresFelipe077/droidsweep/actions/workflows/ci.yml/badge.svg)](https://github.com/AndresFelipe077/droidsweep/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Clean and speed up any Android phone — from your computer over ADB, or from the phone itself with Shizuku.**
Built with Xiaomi / Redmi / POCO (MIUI & HyperOS) in mind, works on any brand. No root needed.

- 💻 **CLI** (`droidsweep`): runs on Linux, macOS and Windows, talks to the phone over ADB. Zero dependencies.
- 📱 **Android app** (`android/`): Jetpack Compose UI, runs the same Rust core on the phone through [Shizuku](https://shizuku.rikka.app/).

> 🇪🇸 The user interface is in Spanish. / La interfaz está en español.

```text
📱 Xiaomi Redmi 14C
   Android 16  ·  OS3.0
   Almacenamiento: 62.51 GB libres de 106.72 GB (40% usado)
   RAM disponible: 1.08 GB de 3.56 GB

▸ Borrando la caché de todas las apps…
  ✔ Caché interna borrada (10.81 GB)
▸ Borrando archivos basura (miniaturas, cachés externas, logs)…
  ✔ Basura borrada (1.42 GB)
✨ Listo. Espacio liberado: 12.22 GB
```

## Features

| | What it does |
|---|---|
| 🧹 **Clean** | Clears the cache of every app, thumbnails, external app caches, MIUI logs and temp files |
| ⚡ **Optimize** | Compiles apps ahead of time with ART so they start faster and use less battery |
| ⚡ **Animations** | Sets animation speed to 0.5× (feels much snappier), 0× or back to 1× |
| 🚫 **Debloat** | Detects ~80 known ad, telemetry and preinstalled apps and lets you pick which to remove |
| ↩️ **Restore** | Brings back any removed app |
| 📂 **Large files** | Lists files over 100 MB so you can decide what to delete (read-only) |
| 🔋 **Battery report** | Battery health and temperature, and which apps drained the most since the last charge (foreground vs background) |
| 💤 **Background limits** | Restrict apps from running in the background (Android's "Restricted" battery mode + standby bucket) |
| 💾 **Storage analysis** | WhatsApp/Telegram media by folder with "delete older than N days", forgotten APKs, duplicate files (size + MD5, keeps the camera original) and real app sizes |
| ⏰ **Wakeups** | Apps that wake the phone from sleep the most (`dumpsys alarm`), shown in the battery report |
| 🔒 **Privacy review** | Apps that used the camera, microphone or location in the last 7 days (and whether in the background), with one-tap revoke |
| 🖥️ **Refresh rate** | Switch the screen between its smooth rate (e.g. 90 Hz) and 60 Hz to save battery |
| 🗓️ **Weekly maintenance** | (app) Clears caches and junk once a week while charging; a quick settings tile cleans with one tap |
| 📡 **Connectivity check** | Explains why mobile data fails (stuck on 3G/H+, no 4G cell, data not registered, APN) per SIM, with reversible fixes: radio reset, temporary LTE-only test, data toggle and an internet test over mobile |
| 📶 **Mobile data** | Mobile and Wi-Fi data per app over the last 30 days, and blocking background mobile data per app |
| 🛡️ **Ad blocking** | System-wide ad and tracker blocking through Private DNS (AdGuard, AdGuard Family, Mullvad); your previous DNS is kept so you can go back |
| 🧊 **Freeze apps** | Disable apps you rarely use: no RAM or battery use, data kept, one tap to unfreeze |

### Safe by design

- Bloatware is removed **only for the current user** (`pm uninstall -k --user 0`):
  system partitions are untouched and every app can be restored.
- Only caches and temporary files are deleted — **never** photos, downloads,
  the trash folder or app data.
- Package names are validated before reaching the shell.
- Essential apps are never restricted or frozen: launcher, keyboard, SMS/phone/assistant
  role holders, clock (alarms), Google Play services/Store/WebView, Shizuku and droidsweep itself.

## Install

**Prebuilt downloads** are on the [Releases page](https://github.com/AndresFelipe077/droidsweep/releases/latest):
`droidsweep-<version>.apk` for the phone, and the CLI for Linux, macOS (Apple silicon) and Windows,
with `SHA256SUMS` to verify them.

To build the CLI yourself you need [ADB](https://developer.android.com/tools/releases/platform-tools)
(`sudo dnf install android-tools` · `sudo apt install adb` · `brew install android-platform-tools`)
and a [Rust toolchain](https://rustup.rs).

```sh
cargo install --git https://github.com/AndresFelipe077/droidsweep
```

## Usage

1. On the phone, enable **Developer options** (tap *Build number* — or *MIUI/HyperOS version* on Xiaomi — 7 times).
2. Turn on **USB debugging**. On Xiaomi also turn on **USB debugging (Security settings)**.
3. Plug in the cable and accept the prompt on the phone.

```sh
droidsweep                     # interactive menu
droidsweep todo                # full clean: caches + junk + kill background apps
droidsweep optimizar           # compile apps (takes a few minutes)
droidsweep animaciones 0.5     # faster animations
droidsweep bloat               # pick bloatware to remove
droidsweep restaurar           # restore removed apps
droidsweep grandes             # list files > 100 MB
droidsweep bateria             # battery health + top consumers
droidsweep apps                # limit background / freeze apps
droidsweep shizuku             # start Shizuku over USB for the Android app
droidsweep almacenamiento      # messaging media, APKs, duplicates, app sizes
droidsweep privacidad          # camera/mic/location access review
droidsweep pantalla 60         # refresh rate (60, 90…)
droidsweep red                 # mobile connectivity diagnosis and fixes
droidsweep datos               # mobile data per app, block background data
droidsweep dns adguard         # ad blocking via Private DNS (adguard, adguard-familia, mullvad, auto, anterior)
droidsweep info                # device summary
```

Removed packages are recorded in `~/.local/share/droidsweep/removed-apps.txt`.
To restore one manually: `adb shell cmd package install-existing <package>`.

## Android app

The app runs the **same Rust core** on the phone. Android does not let a normal
app clear other apps' caches or remove preinstalled apps, so droidsweep uses
[Shizuku](https://shizuku.rikka.app/) to run the Rust core as a small executable
(`droidsweep-agent`) with the `shell` UID — the same powers as `adb shell`.

**On the phone**
0. Download `droidsweep-<version>.apk` from [Releases](https://github.com/AndresFelipe077/droidsweep/releases/latest)
   and install it.
1. Install [Shizuku](https://shizuku.rikka.app/download/) and start it, either with
   *Wireless debugging* (Android 11+, no computer needed) or once over USB with the
   `adb shell …` command shown in Shizuku under *Start via ADB* — or simply `droidsweep shizuku`.
   Shizuku must be started again after every reboot: droidsweep shows a step-by-step guide and,
   if you allow notifications, reminds you after each reboot.
2. On Xiaomi, also enable **USB debugging (Security settings)**.
3. Open droidsweep and grant the Shizuku permission.

**Build** (Android SDK with platform 37.2 and NDK 28, a full JDK 17+, Rust with the Android targets):

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cd android
./gradlew assembleDebug        # also compiles droidsweep-agent with cargo-ndk
./gradlew assembleRelease      # optimized build (R8): much smoother scrolling
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

```
Compose UI ─▶ MainViewModel ─▶ Agent ──Shizuku.newProcess──▶ droidsweep-agent (uid shell)
                                 ▲                              └─▶ droidsweep core + LocalShell
                                 └──────── JSON on stdout ◀──────┘
```

The agent is packaged as `lib/<abi>/libdroidsweep_agent.so` so Android extracts it
to `nativeLibraryDir`. Shizuku *user services* are not used on purpose: they fail
to start on some ROMs (e.g. HyperOS 3 / Android 16), while plain processes work everywhere.

## Architecture

```
src/                  core library + CLI
├── lib.rs        crate root
├── shell.rs      Shell trait + AdbShell (computer) + LocalShell (on device) + device discovery
├── device.rs     model, storage, RAM, battery, packages
├── actions.rs    clean, optimize, animations, debloat, restore, large files
├── bloat.rs      bloatware catalogue
├── battery.rs    battery health + per-app consumption (batterystats)
├── apps.rs       app usage, background restriction, freezing
├── connectivity.rs  mobile network diagnosis (3G/4G, registration, APN) and fixes
├── display.rs    screen refresh rate
├── privacy.rs    camera/microphone/location access review
├── dns.rs        Private DNS ad blocking
├── network.rs    data usage per app, background data restriction
├── storage.rs    messaging media, APKs, duplicates, app sizes
├── shizuku.rs    start Shizuku over ADB
├── registry.rs   removed-apps registry
└── main.rs       CLI / interactive menu (the only part that does user I/O)
agent/                droidsweep-agent: on-device executable with a JSON protocol
android/              Android app (Kotlin, Jetpack Compose, Shizuku)
```

All device access goes through the `Shell` trait, so the core logic is
independent of *how* commands reach the phone. Tests use a mock shell.

## Roadmap

- [x] **On-device app** with Shizuku (`android/`).
- [x] Signed release APK published in GitHub Releases.
- [x] Quick settings tile for one-tap cleaning.
- [ ] Home-screen widget.
- [ ] English UI / i18n.
- [ ] Wireless ADB pairing from the CLI (`adb pair`).
- [x] Prebuilt binaries in GitHub Releases.
- [ ] Per-brand bloatware profiles loaded from a data file.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Bloatware additions are very welcome —
please mention the device and ROM you tested on.

## License

[MIT](LICENSE) © 2026 Andres Pizo
