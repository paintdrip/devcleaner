# DevCleaner trustworthy storage design

Approved direction: all six roadmap items, with tests, a release, and new real screenshots.

1. Expose measured but unsafe candidates with explicit reasons; never select them. No traversal through symbolic links, reparse points, or user exclusions. Incomplete/blocked measurements are not a reclaimable estimate. Keep conservative protection; protect Git tracked paths, including changed files that predate scans.
2. Separate metadata-only discovery from preparing a selection. Metadata, path identity and scope evidence must still match when preparing a review; full content stamps are taken before showing the final confirmation, and compared again immediately before trash. Never move a folder from an outdated approval or without current validation. No permanent deletion or shell/project execution.
3. Retain up to 20 comparable completed snapshots per scope and exclusions; compare any two (added/grown/shrunk/missing), preserving uncertainty. Provide read-only `snapshot` and `diff` commands, privacy-preserving relative paths, optional CI threshold. Unreadable/partial measurements never become false deletions.
4. Display disk availability by actual volume, independent of logical sums and moved-to-trash counters. No claim that logical bytes equal physical released space; unknown remains unknown.
5. English and Russian UI selection, self-contained read-only demonstration with synthetic data (no filesystem scan or Docker mutation), current native screenshots/GIF. Preserve Rust/egui and Windows/Linux support.
6. TDD, full build/test and smoke both platforms, updated docs, green main, verified release assets and SHA256.

References: [Rust DirEntry](https://doc.rust-lang.org/std/fs/struct.DirEntry.html), [pnpm layout](https://pnpm.io/symlinked-node-modules-structure), [Git tracked paths](https://git-scm.com/docs/git-ls-files), [Windows hard links](https://learn.microsoft.com/en-us/windows/win32/fileio/hard-links-and-junctions), [Trash specification](https://specifications.freedesktop.org/trash/latest/). No automatic cleaner, volume prune or remote Docker; no unsafe backup/restore claims.
