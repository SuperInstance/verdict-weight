# Changelog

All notable changes to this project will be documented in this file.

## 0.1.0 — 2026-12-30

### Added

- `run`: `WeightRun` (session id, journal head, actors, changed regions,
  coverage, outcome, window bounds) and `to_verdict_record()`, which emits a
  record in the published `verdict-log/run/v1` `CheckRun` shape: the 14
  required core keys in the published canonical order, plus the documented
  `extensions` slot.
- `run`: `Outcome` (`Accepted`, `Rejected(codes)`, `NoVerdict(why)`),
  `WhyNoVerdict` with a documented mapping onto the published cause
  taxonomy, and a small rejection-code taxonomy with labels.
- `json`: a hand-rolled JSON value and writer — no `serde`, no
  dependencies — whose escaping matches the published writer byte for byte.
- `adapter`: `FromWeightJournal`, turning a weight-journal-shaped summary
  into a `WeightRun`, with typed errors for missing or inconsistent
  evidence.
- `error`: the error taxonomy for malformed runs (no actors with changes,
  coverage over total, time running backwards, a rejection without a code,
  empty or overflowing regions).
- `sha256`: SHA-256 (FIPS 180-4), streaming, no heap, pinned vectors.
- `time`: RFC 3339 rendering of caller-supplied milliseconds at seconds
  resolution.
- Tests: field-contract tests against a transcription of the published
  required keys, a ten-record golden JSONL pinned by SHA-256, an escaping
  table with a parse-back mini parser, cross-mode determinism, the adapter
  rules and the error taxonomy.

### Notes

- MSRV 1.70, verified on installed toolchains (see `RESULTS.md`).
- Zero dependencies; `#![forbid(unsafe_code)]`; `no_std` + `alloc`.
