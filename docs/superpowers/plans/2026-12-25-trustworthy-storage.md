# Trustworthy storage Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** make DevCleaner a trustworthy local storage explorer, growth investigator and reversible review tool.

**Architecture:** scanner produces metadata-only reports and explicit safety state; prepare/execute use fresh identity and content checks. Snapshot/diff and volume measurements stay read-only; UI consumes shared model. Demo bypasses actual scanning and mutations.

**Tech Stack:** Rust, egui/eframe, serde_json, fs2, BLAKE3, Git, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-25-trustworthy-storage-design.md`

## Global Constraints
Windows/Linux; all tests use isolated fixtures; no permanent filesystem deletion, no force push, no bulk Docker prune. No access to excluded paths, no traversal of links. Do not equate logical size and reclaimable bytes.

## Review Focus
- Symlinks within pnpm trees, reparse/junction and blocked paths must not disappear or be selected.
- Git index can change between scan, review and transfer; tracked files stay protected.
- Scan metadata can change while preparation runs; content is rechecked at the final move.
- Unreadable or partial scans do not infer disappearance.
- Demo and volume accounting never operate on users' real artifacts.

## Tasks
- [x] Scanner: red tests for partial pnpm tree, tracked paths and metadata-only scan/prepare race; add typed safety state to reports, no-follow metadata inspection and review preparation; run core tests, review.
- [x] Snapshots/CLI: red tests for relative snapshots, comparison classes, incompatible scope/error state and threshold; implement persisted recent snapshot history and compare CLI; run tests, review.
- [x] UI: connect report blocking, preparation, snapshots and per-volume availability, localize EN/RU and provide fully synthetic demo; red UI/state tests, native smoke and screenshots; review.
- [x] Docs/release: update AGENTS, README and prior plan; version 0.8.0, complete test/lint/build and both native smoke jobs, PR and review; publish only from green main and verify archives/checksums.

Local verification: native Linux smoke on a generated fixture and synthetic demo; four real 1200×820 screenshots and a short GIF. Synthetic benchmark (29,491,200 logical bytes, 7,562 visited): discovery ~27–33 ms without artifact content reads, separate full hashing ~76–101 ms; measurements are fixture-specific, not a speedup guarantee. Independent review fixed nested Git, skipped-coverage inference, ancestry and fresh exclusion issues. Release verification complete: Windows initially failed the new native smoke because the VM exposed OpenGL below 2.0. Windows now uses WGPU with Direct3D12; re-run confirmed both native smoke scenarios, unit/integration suites, builds and packaged CLI. Linux retains Glow and also passes the disposable Docker daemon test. [PR #6](https://github.com/paintdrip/devcleaner/pull/6), [Windows/Linux source CI](https://github.com/paintdrip/devcleaner/actions/runs/51809669857), [publication/download/checksum verification](https://github.com/paintdrip/devcleaner/actions/runs/51810437549), [public v0.8.0](https://github.com/paintdrip/devcleaner/releases/tag/v0.8.0). Source commit `4e63dd5de98f4de1c3f92f1a129fe8f5f149f7d8`. Clippy completes with non-blocking lint warnings. No real user files or live Docker storage were changed.
