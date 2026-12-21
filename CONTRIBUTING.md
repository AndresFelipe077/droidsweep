# Contributing

1. Fork and create a branch: `git checkout -b feat/my-change`.
2. Keep the checks green before opening a PR:
   ```sh
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
3. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).
4. Update `CHANGELOG.md` under **Unreleased**.

## Adding bloatware

Add an entry to `KNOWN` in `src/bloat.rs`. Only add packages that are **safe to
remove for user 0**: the phone must boot and work normally without them. Mention
in the PR which device/ROM you tested it on.

## Code layout

| Path | Responsibility |
|---|---|
| `src/shell.rs` | `Shell` trait, ADB implementation, device discovery |
| `src/device.rs` | Device info (model, storage, RAM, battery, packages) |
| `src/actions.rs` | Cleaning and speed-up operations |
| `src/bloat.rs` | Bloatware catalogue |
| `src/registry.rs` | Local list of removed packages |
| `src/main.rs` | CLI / interactive menu (only file with user I/O) |

The library never prints or reads stdin, so it can be reused by other front ends.

## Releasing

Releases are built and published by `.github/workflows/release.yml` when a tag `vX.Y.Z` is pushed.

1. Bump the version in `Cargo.toml`, `agent/Cargo.toml` and `android/app/build.gradle.kts`
   (`versionName`, and increase `versionCode`), then run `cargo build` to update `Cargo.lock`.
2. Move the `[Unreleased]` entries of `CHANGELOG.md` under `## [X.Y.Z] - YYYY-MM-DD`.
3. Commit, push to `main`, then `git tag vX.Y.Z && git push origin vX.Y.Z`.

The workflow checks that the tag matches every version, builds the CLI for Linux, macOS and
Windows and the Android APK signed with the release key, and publishes them with SHA-256 checksums
and the changelog section as release notes. It refuses to publish an APK signed with a debug key.

The release key lives outside the repository. The workflow needs these repository secrets
(*Settings → Secrets and variables → Actions*):

| Secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | the keystore encoded with `base64 -w0 release.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | keystore password |
| `ANDROID_KEY_ALIAS` | key alias |
| `ANDROID_KEY_PASSWORD` | key password |

For a local signed build, export `DROIDSWEEP_KEYSTORE`, `DROIDSWEEP_KEYSTORE_PASSWORD`,
`DROIDSWEEP_KEY_ALIAS` and `DROIDSWEEP_KEY_PASSWORD` before `./gradlew assembleRelease`;
without them, release builds are signed with the debug key (for testing only).
