# DevCleaner safe releases Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

Goal: review risk, clean safely, compare scans, inspect local Docker. Rust, egui, GitHub Actions.
Design: reuse the existing walker and chart. Keep read-only reports separate from capabilities to move files. Compare content manifests immediately before trash, reject partial states. No permanent filesystem deletion. Store local scope snapshots separately from history. Docker uses a pinned local socket and typed, single-ID decisions independent of filesystem selection.

- [x] 0.3.1 tests/safety.rs, src/safety.rs, state.rs and main.rs. Red test mutation, inaccessible trash, partial batch and 501 records. Implement checks, risk reasons, review removal, retention and free-space accounting. Test with fake mover.
- [x] 0.4.0 src/charts.rs and main.rs. Test filters and exclusion totals. Connect chart actions and sidebar to shared filtering, keyboard-accessible cards, scale tests, native screenshot on a fixture.
- [x] 0.5.0 src/lib.rs, cli.rs and snapshots. Test excluded traversal, nested roots, incomplete cancellation, growth and filtered JSON. Measure first report, elapsed time and visited entries with same fixture.
- [x] 0.6.0 src/docker.rs. Test shared usage and endpoint isolation before mutations. Test cancellation, stopped container and sibling survival on disposable engine. Only address individual immutable IDs.
- [x] Each branch: run cargo fmt --all -- --check, locked clippy, tests with and without desktop, release, GUI smoke, review and PR merge. Require exact green main SHA, release manifest and verified downloads.

Completed through v0.7.0. See the [subsequent roadmap](2026-12-25-trustworthy-storage.md).
