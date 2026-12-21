# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
