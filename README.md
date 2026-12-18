# devcleaner
program that scans your computer to identify old projects, large docker images, and caches, and shows how much disk space you can free up.


## Desktop preview · 0.1.0

DevCleaner is a native Rust application for Windows and Linux built with egui and eframe. No browser, web server or WebView is required. This first version is **read-only**. Docker, global package caches and deletion are planned.

### Run locally

Install stable Rust with Cargo and a platform linker (MSVC C++ build tools on Windows). On Linux use a graphical session with OpenGL and an XDG desktop portal for the folder picker.

```sh
cargo run --release
```

Choose a projects directory, then expand a row to inspect individual directories. The desktop interface is in Russian. Filter by path or by 30, 90 or 180 days without file changes. Cancel discards the partial scan.

### Terminal and tests

```sh
cargo run --no-default-features --bin devcleaner-cli -- scan .
cargo test --no-default-features
```

The [build workflow](https://github.com/paintdrip/devcleaner/actions/workflows/build.yml) tests the scanner and builds both executables. Signed-in GitHub users can download the artifacts from a successful run. On Linux, restore execute permissions after extraction with `chmod +x devcleaner devcleaner-cli`.

### Reading results

- Project boundaries come from Git metadata and JS, Rust, Java, Python, PHP, Go and .NET manifests. Nested projects have their own rows.
- Measured folders include `node_modules`, `.next`, `.nuxt`, `.vite`, Cargo and Maven `target`, Composer `vendor` and Python `__pycache__`. Other output directories may affect the activity date.
- Age is based on the newest file modification outside recognized artifacts, nested projects and Git metadata. It does not measure last use or inspect commits.
- Sizes are logical file lengths. Hard links, compression and sparse files can change physical usage. Links and Windows reparse points are skipped. Read errors can make results incomplete.
