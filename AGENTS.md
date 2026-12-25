# DevCleaner agent guide

DevCleaner is a native Rust/egui disk explorer for development artifacts, Windows and Linux. It measures **logical** bytes and exposes blocked results; the GUI may move selected folders to the OS trash only after user review. The CLI never cleans. Local Docker image removal is separate, restricted to one confirmed unreferenced immutable ID. No bulk prune, container/volume removal, remote contexts or automatic permanent deletion.

## Architecture and file map
- `src/lib.rs`: metadata-only scanner, scopes/manifest rules, revalidation and preparation; `src/cache.rs`: known package cache paths, Python venv and exclusions. Never descend into links, reparse points, or excluded paths. `Report.metadata` authorizes only preparation, `Report.blocked` is read-only.
- `src/safety.rs`: metadata and full content stamps, Git index guard, risk labels, pre-transfer recheck. Do not execute project code or shell commands; Git is queried with literal read-only paths. `src/state.rs`: app-data, exclusions, snapshot history and actual OS-trash transfer.
- `src/snapshots.rs`: schema v1 relative records, scoped compatibility, per-candidate uncertainty, bounded history (20). `src/cli.rs`: read-only `scan`, `snapshot`, `diff`. `src/volumes.rs`: actual available/total capacity by filesystem identity, never an estimate of bytes reclaimed.
- `src/main.rs`: native app and preparation worker, review, snapshot comparison, safe synthetic demo. `src/studio.rs`, `src/charts.rs`, `src/view.rs`: widgets/filtering; `src/i18n.rs`: English/Russian; `src/docker*.rs`: separate pinned local engine API and UI.
- `tests/`: filesystem fixtures and core tests; UI tests in main module. `examples/measure.rs`: reproducible synthetic JS/Rust metadata vs full fingerprint benchmark. `.github/workflows`: tests, native smoke, packaging, releases.

## Run and verify
Install stable Rust, Cargo, MSVC on Windows or Linux linker/graphics prerequisites. Windows uses eframe WGPU with Direct3D 12 enabled (software adapter support for VMs); Linux uses the existing Glow/OpenGL renderer. `cargo run --release` starts GUI; `cargo run --release -- --demo --en` shows synthetic data only. CLI: `cargo run --no-default-features --bin devcleaner-cli -- scan . --json`. Use isolated temporary folders or read-only demo for tests, never delete personal files.

```
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets
cargo test --locked --no-default-features
cargo test --locked --all-features
cargo build --locked --release --bins
cargo run --release --no-default-features --locked --example measure
```

GUI smoke: `devcleaner --smoke <absolute isolated fixture containing dist>` and `devcleaner --smoke-demo --en`; use a real graphics session or Xvfb. Windows/Linux CI must pass before publication. Update README and current native demo screenshots for user-visible changes; `docs/superpowers/specs` and `plans` track approved design and completed changes.

## Release procedure
Bump Cargo package and lock version. Use normal PR to main (never force push), confirm Windows and Linux tests/build/smoke on exact main SHA. Publish by updating `release.json` with matching tag, source SHA, green main push run ID and release notes; publish workflow verifies archives and checksums from downloaded assets. Keep existing releases intact. Never claim successful release until public assets and verification job succeed.

## Official references
- [Rust directory metadata](https://doc.rust-lang.org/std/fs/struct.DirEntry.html), [Unix metadata](https://doc.rust-lang.org/std/os/unix/fs/trait.MetadataExt.html), [NTFS links](https://learn.microsoft.com/en-us/windows/win32/fileio/hard-links-and-junctions)
- [pnpm link layout](https://pnpm.io/symlinked-node-modules-structure), [Git tracked-path index](https://git-scm.com/docs/git-ls-files)
- [Win32 volume path](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumepathnamew) and [volume name](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumenameforvolumemountpointw)
- [Desktop trash specification](https://specifications.freedesktop.org/trash/latest/), [Docker Engine API](https://docs.docker.com/reference/api/engine/), [egui](https://docs.rs/egui/0.31.1/egui/)

Windows rendering references: [eframe NativeOptions](https://docs.rs/eframe/0.31.1/eframe/struct.NativeOptions.html), [wgpu backends](https://docs.rs/wgpu/24.0.5/wgpu/struct.Backends.html), [Microsoft WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp).
