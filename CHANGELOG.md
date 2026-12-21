# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-21

### Added
- Android app (`android/`): Jetpack Compose UI that runs the Rust core on the phone through Shizuku.
- `agent` crate: `droidsweep-agent`, an on-device executable with a JSON protocol, run as the shell user
  via `Shizuku.newProcess` (Shizuku user services crash on HyperOS 3 / Android 16).
- `LocalShell`: runs commands with the local `sh`, for code already running with shell privileges.
- CI job that builds, tests and lints the Android app and uploads the debug APK.

- Battery report (CLI `bateria`, app "Batería" tab): health, temperature, drain since last charge and
  per-app consumption split into foreground and background.
- Background limits and app freezing (CLI `apps`, app "Batería" tab), with last-use info and
  protection for essential apps (launcher, keyboard, telephony roles, clock, Google platform, Shizuku).

- Shizuku made painless: step-by-step guide to start it over Wireless debugging, reminder
  notification after a reboot, `droidsweep shizuku` to start it over USB, and detection of
  restrictions/freezes reverted by the system with one-tap reapply.

- Ad blocking through Private DNS (CLI `dns`, app Home card): AdGuard, AdGuard Family or Mullvad.
  A resolver the user set up themselves (e.g. a family filter) is saved before replacing it and
  can be restored with one tap; replacing it asks for confirmation in the app.

- Mobile data per app (CLI `datos`, app Data tab) from `dumpsys netstats`, with a switch to block
  background mobile data (`cmd netpolicy`). System networking components are protected.

- Storage analysis (CLI `almacenamiento`, app Files tab): WhatsApp/WhatsApp Business/Telegram
  media per folder with deletion of files older than 30/90/365 days, forgotten APKs, duplicate
  files and real app sizes from `dumpsys diskstats`. Deletion is limited to known media folders
  or explicit paths in shared storage, always after confirmation.

- Mobile connectivity diagnosis (CLI `red`, app Data tab card): per SIM registration for calls
  and data, radio technology, signal, whether any 4G cell is visible, allowed network types and
  APN, with plain-language findings. Fixes: radio reset, temporary LTE-only (restores the exact
  previous network types), mobile data toggle and an internet test over the mobile interface.

- Wakeups report: apps that wake the phone the most (CLI `bateria`, app Battery tab).
- Privacy review (CLI `privacidad`, app Apps tab): camera, microphone and location access in the
  last 7 days, background use highlighted, revoke with confirmation.
- Refresh rate switch (CLI `pantalla`, app Home): smooth rate or 60 Hz.
- Quick settings tile "Limpiar" and optional weekly maintenance (WorkManager, while charging):
  caches and junk only, never user files.

### Performance
- Smooth scrolling in long app lists: icons are loaded off the main thread and prefetched with
  the data, filters are memoized and list items declare a content type. Release builds use R8
  and ship Compose baseline profiles (`profileinstaller`). On a Redmi 14C the 99th-percentile
  frame time went from 81 ms to 11 ms.

### Fixed
- Package queries now target user 0 explicitly, so devices with a work profile or second space no longer fail.

## [0.1.0] - 2026-12-21

### Added
- Interactive menu and subcommands (Spanish UI).
- Clear the cache of every app (`pm trim-caches`).
- Clean junk from shared storage: thumbnails, external app caches (`cache` and `.cache`), MIUI logs, temp files.
- Kill background apps.
- Compile apps with ART (`bg-dexopt-job`, falling back to `compile -m speed-profile`).
- Animation scale control (0×, 0.5×, 1×).
- Bloatware catalogue (~80 packages: Xiaomi, third-party, other vendors, Google) with per-user removal.
- Restore removed apps from a local registry.
- Large-file report (read-only).
- Core library behind a `Shell` trait, ready for an on-device front end.
