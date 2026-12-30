# verdict-weight

**Claim (falsifiable):** every weight-edit window can be turned into a
`verdict-log/run/v1` record whose 14 required core keys are present, in the
published canonical order, with byte-identical JSONL across build modes —
measured: 43 of 43 tests pass in debug and release on toolchains 1.70.0,
1.85.0 and 1.99.1, and the 10-record golden JSONL hashes to
`26c9f388efaf5528a61361d281981aa385e0bc8b600ee23b69c773caf1631fa5` in every
one of those runs. Threshold: the key set, the canonical key order and the
golden digest must all hold exactly; the test suite fails otherwise.

A live weight edit is only worth keeping if you can answer, months later,
*which bytes was this verdict about?* A write journal answers "what changed".
A decision answers "was it acceptable". Nothing joins the two, so the wrong
edit can be certified. `verdict-weight` joins them: it takes the summary of
one edit window — who edited, which byte ranges changed, how much of the model
was checked, what the verdict was — and emits one record in the published
`verdict-log/run/v1` shape, carrying the journal head that identifies the
exact bytes the verdict was taken over.

- Zero external dependencies. `#![forbid(unsafe_code)]`.
- `no_std` + `alloc` core: the emitter reads no clock, touches no file and
  opens no socket.
- Deterministic: the same run always produces the same bytes, in debug and in
  release, on every toolchain.
- SHA-256 implemented from FIPS 180-4 (a public standard), with pinned
  vectors.
- MSRV: 1.70 (verified; see `RESULTS.md`).

## What is in the box

| Module | What it does |
|---|---|
| `run` | `WeightRun`: the edit-window summary (session id, journal head, actors, changed regions, coverage, outcome, timestamps) and `to_verdict_record()`, which emits the record |
| `json` | A hand-rolled JSON value and writer: no `serde`, no dependencies, escaping that matches the published writer byte for byte |
| `adapter` | `FromWeightJournal`: turns a weight-journal-shaped summary into a `WeightRun`, with typed errors for inconsistent evidence |
| `error` | The error taxonomy: every malformed run has a typed error |
| `sha256` | SHA-256 (FIPS 180-4), streaming, no heap |
| `time` | RFC 3339 rendering of caller-supplied milliseconds (seconds resolution, sub-second digits truncated) |

## Quick start

```rust
use verdict_weight::{Coverage, Outcome, WeightRun};

let run = WeightRun {
    session_id: [0x11; 32],
    journal_head: [0x22; 32],
    actors: vec![7],
    changed_regions: vec![(0, 4096, [0x33; 32], [0x44; 32])],
    coverage: Coverage { checked: 4096, total: 8192 },
    outcome: Outcome::Accepted,
    started_ms: 1_700_000_000_000,
    ended_ms: 1_700_000_000_500,
};

let record = run.to_verdict_record().unwrap();
assert!(record.starts_with("{\"check\":\"weight-edit\""));
```

Turning journal evidence into a run:

```rust
use verdict_weight::{FromWeightJournal, JournalSummary, Outcome};

let run = WeightRun::from_journal_summary(&summary, Outcome::Rejected(vec![1, 3]))?;
```

A runnable example lives in `examples/emit_demo.rs`:

```sh
cargo run --example emit_demo
```

## The record

The emitter produces one JSON object with the 14 core `verdict-log/run/v1`
keys, always present, in the published canonical order, plus the single
documented `extensions` slot:

```json
{"check":"weight-edit","tool":"verdict-weight","tool_version":"0.1.0","started_at":"2023-11-14T22:13:20Z","ended_at":"2023-11-14T22:13:21Z","exit_code":null,"status":"pass","cause":null,"coverage":{"checked":4096,"total":8192,"unit":"region_bytes"},"peak_mem_bytes":null,"diagnostic":"accepted; 1 actor(s), 1 region(s)","artifact":"weight-journal","artifact_digest":"sha256:44bd7ae6…","timeline":[{"at":"2023-11-14T22:13:20Z","event":"edit_window_opened","detail":"1 actor(s), 1 region(s)"},{"at":"2023-11-14T22:13:21Z","event":"verdict","detail":"accepted"}],"extensions":{"verdict_weight":{"session_id":"8de0b3c4…","journal_head":"44bd7ae6…","actors":[7],"regions":[{"offset":0,"len":4096,"old_digest":"4bf5122f…","new_digest":"dbc1b4c9…"}],"outcome":"accepted","reject_codes":[],"no_verdict_reason":null}}}
```

| key | value |
|---|---|
| `check` | `"weight-edit"` |
| `tool` | `"verdict-weight"` |
| `tool_version` | this crate's version |
| `started_at` / `ended_at` | RFC 3339 of the window bounds, or `null` when the bound is 0 (unknown) |
| `exit_code` | `null` — an edit window is not a process |
| `status` | `pass`, `reject` or `no_verdict` |
| `cause` | `null` for pass/reject; a published cause for no-verdict |
| `coverage` | `{checked, total, unit}`, unit `region_bytes` |
| `peak_mem_bytes` | `null` |
| `diagnostic` | a one-line human summary |
| `artifact` | `"weight-journal"` — the evidence the verdict was taken over |
| `artifact_digest` | `sha256:<64 hex>` of the journal head, or `null` when no journal is attached |
| `timeline` | two events: the window opening and the verdict |
| `extensions` | the `verdict_weight` slot: session, actors, regions, outcome |

Key order is fixed and documented, and the extension slot has its own fixed
order: `session_id`, `journal_head`, `actors`, `regions`, `outcome`,
`reject_codes`, `no_verdict_reason`.

### Verdicts

- `Outcome::Accepted` → `status: "pass"`.
- `Outcome::Rejected(codes)` → `status: "reject"`, `cause: null`, with the
  reason codes listed in `extensions.verdict_weight.reject_codes` and
  spelled out in `diagnostic`. A rejection must name at least one code.
- `Outcome::NoVerdict(why)` → `status: "no_verdict"` with the published
  cause the reason maps to. A no-verdict is never a rejection.

The published cause taxonomy has no "the check covered too little" entry, so
`WhyNoVerdict::CoverageTooSmall` maps to `resource_limit` — the closest
published cause — and the record's diagnostic says which reason it was.

## Evidence labels

| Label | Meaning |
|---|---|
| [measured] | Numbers produced by this crate's own test suite in this workspace; see `RESULTS.md` |
| [proved: path] | Read directly in a cited file of this workspace |
| [unverified] | Not checkable here |

## What it is for

Post-hoc auditability of live weight edits. When an edit window is reviewed —
accepted, refused, or left without a verdict — the review should leave behind
one record that names the actor, the byte ranges, the coverage it was taken
over, the reason for the outcome, and the journal head that pins the exact
bytes judged. This crate is the piece that writes that record, in a shape an
existing verifier already knows how to read.

It is deliberately small: a schema binding, a deterministic writer and an
adapter. It does not evaluate models, does not decide whether an edit is
good, and does not sign anything.

## What this crate is not

- Not a checker. It never decides whether an edit is acceptable; it records
  the decision it is given.
- Not a JSON library. The writer emits one fixed shape; there is no parser
  here (the tests carry a small one of their own).
- Not a schema validator. The crate has zero dependencies, so it does not run a
  JSON Schema implementation; the field contract is the published schema and
  the transcription in `docs/verdict-log-mapping.md`.
- Not an attestation envelope. No signatures, keys, transparency log or
  timestamp authority. Wrap the record externally if you need one.

## Limitations

- Timestamps are caller-supplied milliseconds, rendered at seconds
  resolution; the crate neither generates nor checks wall-clock time.
- The journal head is trusted as given: it is a SHA-256 chain head, but this
  crate does not verify the chain that produced it.
- `Coverage` counts bytes of weight region, not tensors or parameters; the
  unit is a convention shared with the weight-journal crate.
- The adapter carries record-scoped digests. A multi-region record's
  per-region digests are checked for presence but are not carried into the
  run (the run's region tuple has exactly two digest slots).
- Error types implement `Display` and `Debug` but not `std::error::Error`,
  because `core::error::Error` postdates the 1.70 MSRV.

## Layout

- `docs/verdict-log-mapping.md` — the field-by-field mapping and its
  provenance
- `RESULTS.md` — measured counts, gates, honest limits
- `CHANGELOG.md`
- `LICENSE-MIT`, `LICENSE-APACHE`
