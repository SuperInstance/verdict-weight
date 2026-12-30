# RESULTS — verdict-weight 0.1.0

**Date:** 2026-12-30 AKST.
**Spec:** `weightloom/CRATE-MAP.md` C4 (verdict-weight) + the crate brief.
**Reference read:** the published `verdict-log` crate in this workspace
(`gln-crates/stage3/verdict-log`, version 0.1.3) — read-only reference, no
dependency, no code copied.

## Evidence labels

| Label | Meaning |
|---|---|
| [measured] | Produced by this crate's test suite in this workspace, on the toolchains named below |
| [proved: path] | Read directly in a cited workspace file |
| [unverified] | Not checkable here |

## The contract, verified against the reference source

The 14 core keys, their canonical order and the sub-object shapes were
transcribed into `tests/contract.rs` from the reference crate and asserted
against every emitted record.

| What was verified | Reference source (read-only) | Result |
|---|---|---|
| The 14 required core keys are always present | `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:49` | [measured] 10 of 10 golden fixtures |
| No unknown top-level key is emitted | `gln-crates/stage3/verdict-log/src/model.rs:613-629` (`KEYS`, 15 accepted keys) | [measured] 10 of 10 |
| Canonical key order is the published order | `gln-crates/stage3/verdict-log/src/model.rs:556-603` (`CheckRun::to_json_value`) | [measured] 10 of 10 |
| Optional values are `null`, never absent | `gln-crates/stage3/verdict-log/src/model.rs:556-603` | [measured] 10 of 10 |
| `status` is one of the five published values | `gln-crates/stage3/verdict-log/src/model.rs:21-32` | [measured] 10 of 10 |
| `cause` obeys the cross-field rules (pass/reject carry none; no-verdict carries one, never `not_run`) | `gln-crates/stage3/verdict-log/src/model.rs:480-538` and `schema/verdict-log.run.v1.schema.json:72-120` | [measured] 10 of 10 |
| `coverage` is exactly `{checked, total, unit}` with `checked <= total` | `schema/verdict-log.run.v1.schema.json:29`; the `checked <= total` invariant is enforced in Rust only (`gln-crates/stage3/verdict-log/src/model.rs:220-238`) | [measured] 10 of 10 |
| `timeline` events are exactly `{at, event, detail}` | `schema/verdict-log.run.v1.schema.json:39` | [measured] 20 of 20 events |
| `extensions` is an object; the slot is the documented one | `gln-crates/stage3/verdict-log/src/model.rs:600-602` | [measured] 10 of 10 |
| `artifact_digest` follows the `sha256:<64 hex>` convention | `gln-crates/stage3/verdict-log/README.md` §CheckRun | [measured] 9 of 10 (one fixture attaches no journal, so the digest is `null`) |
| String escaping matches the published writer | `gln-crates/stage3/verdict-log/src/json.rs:225-244` (`write_escaped`) | [measured] 32 of 32 control characters, quote, backslash and non-ASCII round trip |

## Measured counts

### Golden fixtures

Ten fixtures, one JSONL record each, in `tests/golden/verdict-weight.golden.jsonl`:

| # | Fixture | Shape exercised |
|---|---|---|
| 1 | accepted, single actor | `pass`, one region, coverage 4096/8192 |
| 2 | rejected with two codes | `reject`, codes `1` (effect_regressed) and `3` (coverage_too_small), two actors |
| 3 | no verdict: coverage too small | `no_verdict` + `resource_limit` |
| 4 | no verdict: evidence missing | `no_verdict` + `broken_input`; no journal attached, so `artifact_digest` is `null` |
| 5 | no verdict: unsupported construct | `no_verdict` + `unsupported_construct` |
| 6 | no verdict: resource limit | `no_verdict` + `resource_limit` |
| 7 | no verdict: operator abort | `no_verdict` + `operator_abort` |
| 8 | empty coverage edge | zero regions, coverage 0/0, unknown timestamps |
| 9 | multi-actor | four actors, six regions |
| 10 | many regions | 256 regions, coverage 1048576/1048576 (digest stability) |

Pinned SHA-256 of the serialized golden file:

```text
28e9a2ed099812ea94ce5f9981c210555147cf1ebc80b9d17af723f1c996e1d7
```

[measured] The same value was produced by this crate's own SHA-256
(`verdict_weight::sha256`) and by `sha256sum` on the same file, in debug and
release, on toolchains 1.70.0, 1.85.0, 1.99.1 and nightly.

### Escaping table

[measured] 32 of 32 control characters (U+0000..U+001F) round trip through a
write/parse-back cycle with the test's own mini parser, and each uses the
documented escape (`\b`, `\t`, `\n`, `\f`, `\r`, or `\u00xx` with
lowercase hex). The double quote, the backslash and a mixed non-ASCII string
(é, 日本語, 🌍) round trip as well; non-ASCII is passed through as UTF-8 and
not escaped. No emitted record contains a raw control character.

### Determinism

| Check | Result |
|---|---|
| Same input, 25 repeats in one process | [measured] byte-identical, 25 of 25 |
| Equal runs built independently | [measured] byte-identical |
| Debug build vs release build of `examples/emit_demo.rs` | [measured] byte-identical (both `2200dc8c3d5787768e640ed637cc38f708858ea0282e87791705ed68e9876785`) |
| Golden digest in debug and release | [measured] identical |

### Test counts

43 tests per mode (3 unit in `src/`, 40 integration in `tests/`), plus one
ignored helper that regenerates the golden file on purpose. All 43 pass in
debug and in release.

## Gates

| Gate | Result |
|---|---|
| `cargo test` (debug, 1.99.1) | 43/43 pass |
| `cargo test --release` | 43/43 pass |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` | clean |
| `cargo package` | ok — 25 files, 183.2 KiB (40.4 KiB compressed), package verified by rebuilding |
| `cargo build --target thumbv7em-none-eabihf` | ok (`no_std` + `alloc`) |

The embedded target was already installed (`rustup target list --installed`);
no rustup downloads were performed [measured: session log].

## MSRV verification

`rust-version = "1.70"`, edition 2021. The full 43-test suite was run on
**installed** toolchains [measured]:

| Toolchain | Result |
|---|---|
| 1.70.0 (MSRV floor, `Cargo.lock` moved aside for the run) | 43/43 pass |
| 1.85.0 | 43/43 pass |
| 1.99.1 (stable, default) | 43/43 pass (debug + release) |
| nightly | 43/43 pass |

Other installed toolchains (1.72–1.88, 1.101.0) were not exercised; the floor
and the three points above cover the claim.

## Name availability

`curl -s -A '<agent>' https://crates.io/api/v1/crates/verdict-weight` →
**404** (`crate `verdict-weight` does not exist`) at gate time [measured:
this session]. The crate was **not** published.

## Discrepancies and judgement calls

1. **The published cause taxonomy has no coverage-shortfall entry.** The
   reference taxonomy is `capacity`, `version_skew`, `unsupported_construct`,
   `resource_limit`, `broken_input`, `not_run`, `operator_abort`
   [proved: `gln-crates/stage3/verdict-log/src/model.rs:85-129`]. "The check
   covered too little of the model" fits none of them exactly, so
   `WhyNoVerdict::CoverageTooSmall` maps to `resource_limit` and the
   record's diagnostic names the real reason. Documented in
   `docs/verdict-log-mapping.md`.
2. **The mapping doc in the journal lane and the published schema agree on
   the key set** (14 core keys plus `extensions`) [proved:
   `weightloom/crates/weight-journal/docs/verdict-log-mapping.md` vs
   `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:49`].
   No conflict needed resolving; the published schema wins and is what the
   tests transcribe.
3. **The two adapters are complementary, not contradictory.** The journal
   adapter deliberately never emits `reject` ("a journal records evidence;
   refusing an edit is a verdict-layer concern"). This crate is that
   verdict layer, so it does emit `reject`. Both emit the same shape, with
   the same canonical key order.
4. **Escaping follows the published writer, not the journal adapter.** The
   published writer uses the short escapes `\b`, `\f`, `\n`, `\r`,
   `\t` [proved: `gln-crates/stage3/verdict-log/src/json.rs:225-244`],
   while the journal lane's adapter writer escapes every control character as
   `\u00xx`. Records from this crate are byte-comparable with the reference
   crate, not with the journal adapter's writer.
5. **A record carries no `$schema` key.** The published `check_run`
   definition has `additionalProperties: false` and no `$schema` member
   [proved: `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:44-70`];
   the schema identifier lives in the document-level `RunReport`, not in a
   check run. This crate therefore exposes `SCHEMA` as a constant and does
   not inject a key that would make the record invalid.
6. **Edition and MSRV differ from the reference crate** (edition 2021 /
   rust-version 1.70 here; edition 2024 / 1.85 there). The shape is
   unaffected.
7. **The record-level digest pair is record-scoped.** A multi-region journal
   record's per-region digests are checked for presence at the adapter
   boundary but are not carried into the run, because the run's region tuple
   has exactly two digest slots. Stated in the README's limitations.

## Honest limits

1. **No JSON Schema validation.** The crate has zero dependencies and does not
   run a JSON Schema implementation. The contract is the published schema,
   transcribed into the tests with provenance.
2. **The journal chain is not verified here.** `journal_head` is trusted as
   given; this crate records which journal the verdict was taken over, it
   does not check that journal.
3. **Timestamps are caller-supplied.** The crate never reads a clock and
   truncates sub-second digits (documented, not rounded).
4. **Coverage is a byte count.** `region_bytes` is a convention shared with
   the journal lane; the crate does not know what a "unit" means to the
   checker that produced the number.
5. **The adapter reads a locally defined summary.** It mirrors the journal's
   record layout (region = offset + len + digest) rather than importing the
   journal crate, so the composition edge is a shape agreement until the
   journal crate publishes a stable summary API.
6. **A rejection code taxonomy is a convention.** The five codes in
   `run` are the crate's own; unknown codes are labelled `unknown_code`
   rather than rejected.
7. **The golden file is generated by this crate.** It pins the emitter's
   output against itself, which detects drift but cannot certify correctness
   against the reference implementation.

## Files

- `src/`: `lib.rs`, `run.rs`, `json.rs`, `adapter.rs`, `error.rs`,
  `sha256.rs`, `time.rs`
- `tests/`: `common/mod.rs` (fixtures + mini JSON parser), `contract.rs`,
  `golden.rs`, `golden/verdict-weight.golden.jsonl`, `escaping.rs`,
  `determinism.rs`, `adapter.rs`, `errors.rs`
- `examples/emit_demo.rs`
- `docs/verdict-log-mapping.md`, `README.md`, `CHANGELOG.md`,
  `LICENSE-MIT`, `LICENSE-APACHE` (copied from
  `../weight-journal/`)
