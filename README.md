# DevCleaner

Find large development folders, understand what they contain, and review each move to the system trash. Native Rust desktop application for Windows and Linux.

**[Download for Windows x64](https://github.com/paintdrip/devcleaner/releases/download/v0.7.0/devcleaner-v0.7.0-windows-x64.zip)** · **[Download for Linux x64](https://github.com/paintdrip/devcleaner/releases/download/v0.7.0/devcleaner-v0.7.0-linux-x64.tar.gz)** · [All releases and checksums](https://github.com/paintdrip/devcleaner/releases)

Extract the archive and run `devcleaner.exe` or `./devcleaner`. Both downloads include the read-only CLI. The desktop interface currently uses Russian.

## Inside the app

The ring and project bars use the same colors. Mint tracks dependencies, violet marks builds, and amber shows cache files. Choose a segment to filter folders, or select a project bar to open its details.

![DevCleaner storage overview with a category breakdown and four projects](docs/images/view-0.png)

### Review before cleanup

Filter by path, logical size, risk and age. Expand a project to check its stack, directory timestamps and recovery warnings. Exclude an individual folder or the entire project. The selection bar stays visible while you scroll. Review every full path before confirming.

![Expanded project details with risk labels and exclusion controls](docs/images/view-1.png)

<details>
<summary>First launch</summary>

![Choose a directory or scan local disks](docs/images/view-2.png)

</details>

*Screens captured from the native Linux app on a synthetic workspace. [Manrope](assets/OFL.txt) is bundled under the SIL Open Font License.*

## Scanning and cleanup

- Choose a folder or select **Whole system** for fixed Windows drives or the Linux root tree with common local filesystems. System mode skips common OS and application directories, trash, and on Linux most virtual and remote mounts. It runs with your current permissions. Folder mode can inspect excluded locations directly.
- Filter by project path or inactivity. The ring shows logical bytes by category. The bars compare the four largest matching projects. Their lengths are relative to the largest one.
- Expand a project, check individual directories, then press **Clean**. Changing filters clears the selection. Review every full path before confirming. Close build tools first.
- Selected directories move **in their entirety**, including local changes, to the OS trash. Restore from there if necessary. Empty the trash yourself to reclaim space. When trash is unavailable, the app reports an error. Reinstall dependencies or rebuild as needed.
- The CLI is read-only. Docker inspection and image removal are desktop-only.



### Local Docker

Open the Docker tab to query the local engine through /var/run/docker.sock or the Windows docker_engine pipe (Engine API v1.47). The app ignores Docker contexts and remote environment variables. If the socket is missing or inaccessible, filesystem scanning remains available.

Layer totals come directly from the engine. Shared layers are reported per image and never summed into the total. Build cache is read-only. You may select one unreferenced image by full ID after checking its tags. This is irreversible. A fresh check includes stopped containers, and the engine is asked to preserve parent images and reject forced removal. There is no bulk prune, container removal or volume removal.

### Review first

Select recommended is intentionally conservative. Only recognized Python bytecode with a matching source can qualify. Modification age does not establish safety. Dependency and build folders can contain manual edits. Link-containing trees and unreadable content are excluded. The scan fingerprints files and checks them again before each move. Stop writers first because another process can still change files during a check. Clearing history affects only the local log, which retains at most 500 entries.

### Extended cleanup

- **Package caches** and **Whole system** inspect the current user's npm _cacache, Yarn Classic v6 and Berry global cache, pnpm store and metadata, pip HTTP/wheels, Cargo registry archives, Gradle caches and downloaded Maven versions. Maven entries require remote provenance for all artifacts. Local installs and mixed or unrecognized version directories are skipped. Custom package manager configs are not parsed. Close package managers first. Offline builds may require another download.
- **Folder age** uses the latest observed modification within each output, including directories. Filter by 30, 90 or 180 days. Python environments require pyvenv.cfg and a standard activation script. VIRTUAL_ENV protects the inherited active environment. The app cannot determine whether other tools still use an environment.
- **Select all** includes every matching folder across pages. Check the preview, especially dist and build, which can contain manually edited files.
- **Exclusions** protects selected paths, descendants and containing folders from cleanup. **History** shows the last 500 cleanup results. Local files excluded.json and history.log under %LOCALAPPDATA%/DevCleaner or $XDG_DATA_HOME/DevCleaner (default ~/.local/share/DevCleaner) contain paths in plain text.

### Run locally

Install stable Rust with Cargo and a platform linker (MSVC C++ build tools on Windows). On Linux use a graphical session with OpenGL and an XDG desktop portal for the folder picker.

```sh
cargo run --release
```

The interface is in Russian. Cancelled previews stay read-only and do not replace completed snapshots.

### Workspaces and snapshots

Save a named set of folders from the sidebar. Nested folders are scanned once. User exclusions are applied before descent. Live results are provisional. Completed scans store the latest local JSON snapshot per scope and exclusion list, alongside workspaces.json in the app data directory. Paths are stored in plain text. The growth section shows the five largest increases. Changed exclusion lists start a new baseline.

### Read-only CLI

```sh
devcleaner-cli scan ./projects --json --min-size 1048576 --older-than 30
```

The minimum is inclusive in logical bytes. Age is the minimum number of full 24-hour days since the newest observed change in the folder. Both flags accept non-negative integers. JSON contains `items` (project, path, bytes, age_days), filtered `logical_bytes`, visited, errors, excluded and links. Unknown ages are null and excluded by a positive age filter.

### Reproduce a scan

Run `cargo run --release --no-default-features --locked --example measure` on Linux. Set `SKIP_HALF=1` to exclude one subtree. Each run creates 120 projects with 60 files of 4096 bytes each. The first result is provisional. Compare total times at equal visited counts before drawing conclusions.

### Terminal and tests

```sh
cargo run --no-default-features --bin devcleaner-cli -- scan .
cargo test --no-default-features
```

The [build workflow](https://github.com/paintdrip/devcleaner/actions/workflows/build.yml) tests the scanner and builds both executables. Signed-in GitHub users can download the artifacts from a successful run. On Linux, restore execute permissions after extraction with `chmod +x devcleaner devcleaner-cli`.

### Reading results

- Project boundaries come from Git metadata and JS, Rust, Java, Python, PHP, Go and .NET manifests. Nested projects have their own rows.
- Measured folders include `node_modules`, `dist`, `build`, `.next`, `.nuxt`, `.vite`, Cargo and Maven `target`, Composer `vendor` and Python `__pycache__`. Except for Python caches, these must be direct children of a matching project. Other output directories may affect the activity date.
- Project age is based on the newest file modification outside recognized artifacts, nested projects and Git metadata. It does not measure last use or inspect commits.
- Sizes are logical file lengths. Hard links, compression and sparse files can change physical usage. Links and Windows reparse points are skipped. Read errors can make results incomplete.
