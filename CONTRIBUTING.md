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
