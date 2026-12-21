# droidsweep

[![CI](https://github.com/AndresFelipe077/droidsweep/actions/workflows/ci.yml/badge.svg)](https://github.com/AndresFelipe077/droidsweep/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Clean and speed up any Android phone from your computer, over ADB.**
Built with Xiaomi / Redmi / POCO (MIUI & HyperOS) in mind, works on any brand.
No root, no app to install on the phone, zero dependencies.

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

### Safe by design

- Bloatware is removed **only for the current user** (`pm uninstall -k --user 0`):
  system partitions are untouched and every app can be restored.
- Only caches and temporary files are deleted — **never** photos, downloads,
  the trash folder or app data.
- Package names are validated before reaching the shell.

## Install

Requirements: [ADB](https://developer.android.com/tools/releases/platform-tools)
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
droidsweep info                # device summary
```

Removed packages are recorded in `~/.local/share/droidsweep/removed-apps.txt`.
To restore one manually: `adb shell cmd package install-existing <package>`.

## Architecture

```
src/
├── lib.rs        crate root
├── shell.rs      Shell trait + AdbShell + device discovery
├── device.rs     model, storage, RAM, battery, packages
├── actions.rs    clean, optimize, animations, debloat, restore, large files
├── bloat.rs      bloatware catalogue
├── registry.rs   removed-apps registry
└── main.rs       CLI / interactive menu (the only part that does user I/O)
```

All device access goes through the `Shell` trait, so the core logic is
independent of *how* commands reach the phone. Tests use a mock shell.

## Roadmap

- [ ] **On-device app** — run droidsweep from the phone itself, no computer needed:
  - Android UI (Kotlin + Jetpack Compose) calling this Rust core through JNI
    ([`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk) / [UniFFI](https://github.com/mozilla/uniffi-rs)).
  - A `ShizukuShell` implementing `Shell` via [Shizuku](https://shizuku.rikka.app/), which grants
    ADB-level permissions on the phone through Wireless debugging (Android 11+).
    Without it, Android does not let a normal app clear other apps' caches or remove preinstalled apps.
- [ ] English UI / i18n.
- [ ] Wireless ADB pairing from the CLI (`adb pair`).
- [ ] Prebuilt binaries in GitHub Releases.
- [ ] Per-brand bloatware profiles loaded from a data file.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Bloatware additions are very welcome —
please mention the device and ROM you tested on.

## License

[MIT](LICENSE) © 2026 Andres Pizo
