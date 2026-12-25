# DevCleaner

**Find where your development disk space went, understand what grew, and review safe cleanup candidates.** Native Rust desktop application for Windows and Linux. Local-first, no account, MIT licensed.

[Windows x64](https://github.com/paintdrip/devcleaner/releases/download/v0.8.0/devcleaner-v0.8.0-windows-x64.zip) · [Linux x64](https://github.com/paintdrip/devcleaner/releases/download/v0.8.0/devcleaner-v0.8.0-linux-x64.tar.gz) · [Releases and checksums](https://github.com/paintdrip/devcleaner/releases)

Extract and run `devcleaner.exe` or `./devcleaner`. Both archives include the read-only CLI. Switch between English and Russian in the sidebar. Choose **Try demo** to see a synthetic workspace without scanning your disk or talking to Docker.

## See it in action

![Short walkthrough of actual DevCleaner demo windows: overview, project protection, snapshot growth](docs/images/demo.gif)

## Explore storage

![Current DevCleaner 0.8 overview with logical sizes and volume capacity](docs/images/view-0.png)

- Scan a folder, a named set of folders or local disks. Results stream as provisional observations; cancelled scans never authorize cleanup.
- Explore the interactive category ring, project details, age, risk, search and logical size filters. A blocked or partially measurable artifact (for example pnpm's linked `node_modules`) stays visible with a reason, but cannot be selected. Links and reparse points are never traversed. Explicit exclusions are applied before descent.
- Capacity cards show the filesystem's **available / total** space for measured volumes. Logical bytes, moved-to-trash bytes and physical free space are distinct. Compression, sparse files, hard links and shared allocation pools make actual savings uncertain. Trash does not free space until it is emptied through the OS.

## Review before cleanup

![Current DevCleaner project detail with a Git-protected build directory](docs/images/view-1.png)

Discovery reads metadata, not artifact file contents (package provenance markers may be read). Select eligible folders; the application verifies the selected metadata and computes content fingerprints **before** showing the final confirmation. Only verified Python bytecode can be recommended. On confirmation, the app checks each fingerprint again immediately before moving the folder. Changed/blocked/inaccessible folders stay put. Git is queried read-only: tracked paths, uncertain indexes, nested repositories, active inherited Python environments, links and exclusions are protected. Untracked files may contain important edits, too. Git must be available to verify a Git workspace. Close build tools and package managers first: concurrent writes and races cannot be ruled out.

Selected folders are moved **in their entirety** into the OS trash, including local edits. Restore through the OS trash if needed. If trash is unavailable, the operation fails; there is no permanent deletion fallback. Clear history affects only the local log (500 entries).

## What grew since the last build?

![Current DevCleaner snapshot comparison](docs/images/view-2.png)

Compare any two of the latest 20 snapshots of the same workspace and exclusion list. The report separates new, growing, shrinking, missing and unknown items; an unavailable/partial observation is never proof a path was deleted. Relative paths and scope hashes are stored locally. In system mode the relative path may still contain private names, as can ordinary scan output; review before sharing. Sizes do not establish which process caused growth.

<details><summary>Русский интерфейс</summary>

![Current DevCleaner Russian UI](docs/images/view-ru.png)

</details>

*Screens from the native Linux GUI, with synthetic demo data. [Manrope font license](assets/OFL.txt).*

## Read-only CLI

```sh
devcleaner-cli scan ./projects --json --min-size 1048576 --older-than 30
devcleaner-cli snapshot ./projects --scope demo-build --output before.json
# After a build, collect another snapshot.
devcleaner-cli snapshot ./projects --scope demo-build --output after.json
devcleaner-cli diff before.json after.json --max-growth 536870912
```

`scan` emits logical size and `blocked_reason` for read-only candidates. `snapshot` defaults to stdout and `--output` creates a new file without overwriting an existing one. For `diff`, scope IDs must match; use the same explicit ID only for equivalent checkouts. It emits JSON and exits 0 on success, 2 if known growth exceeds the supplied threshold, and 1 on error or uncertain comparison when a threshold is supplied. Relative snapshot paths can still identify project names.

## Supported artifacts
- JS/TS: `node_modules`, `dist`, `build`, `.next`, `.nuxt`, `.vite` with matching manifests; Rust/Maven `target`, Gradle/Python `build`, PHP Composer `vendor`, Python `__pycache__` and environments with `pyvenv.cfg` and activation marker. Nested project boundaries are respected. Project age uses file modification time rather than last use or commits.
- Current-user package caches: npm, Yarn Classic/Berry, pnpm, pip, Cargo registry archives, Gradle and remote-provenance Maven versions. Custom package-manager configs are not parsed. Some environment overrides are recognized; uncertain/local Maven entries are skipped or blocked. Offline builds may require another download.
- System mode limits OS/application directories and most remote/virtual Linux mounts; it never elevates permissions. Read errors and skipped paths can make totals incomplete.
- Docker: pinned local `/var/run/docker.sock` or Windows `docker_engine` pipe (Engine API v1.47). Inspect images and read-only build cache. Shared layers are reported per image, never summed as total. Only one specified unreferenced image can be removed after a fresh check including stopped containers. This is irreversible; no bulk prune, volumes, containers, or force.

## Run and test

Install stable Rust and Cargo, a platform linker (MSVC on Windows), and a graphical session with OpenGL and XDG portal on Linux. Windows uses WGPU (Direct3D 12/Vulkan, including supported software adapters), avoiding the OpenGL 2 requirement in virtual machines.

```sh
cargo run --release
cargo run --release -- --demo --en
cargo test --locked --no-default-features
cargo test --locked --all-features
cargo clippy --locked --all-features --all-targets
cargo fmt --all -- --check
cargo build --locked --release --bins
cargo run --release --no-default-features --locked --example measure
```

The synthetic benchmark generates 120 JS/Rust projects with 60 files each, measures first result, total metadata time and separate full-content fingerprint bytes/time. `LARGE_FIXTURE=1` increases test file size; `SKIP_HALF=1` excludes one subtree. Compare equal fixture sizes and visited counts, not arbitrary CPU timings. [CI](https://github.com/paintdrip/devcleaner/actions/workflows/build.yml) tests/builds both platforms and runs the native GUI on isolated fixtures. [Contributor architecture and release guide](AGENTS.md) · [Design](docs/superpowers/specs/2026-12-25-trustworthy-storage-design.md).
