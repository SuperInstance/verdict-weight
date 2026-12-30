# The `verdict-log/run/v1` mapping for `verdict-weight`

This crate emits records in the published `verdict-log/run/v1` shape without
depending on the `verdict-log` crate. This file is the contract: every field
below says where it comes from and which rule of the published schema it
satisfies.

## Provenance

The reference is the `verdict-log` crate in this workspace
(`gln-crates/stage3/verdict-log`, version 0.1.3), read as a reference only.
The lists the tests transcribe come from these places:

| What | Where |
|---|---|
| The 14 required core keys of a check run | `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:49` |
| The 15 keys the reference parser accepts (the 14 plus `extensions`) | `gln-crates/stage3/verdict-log/src/model.rs:613-629` (`KEYS`) |
| The canonical emission order of those keys | `gln-crates/stage3/verdict-log/src/model.rs:556-603` (`CheckRun::to_json_value`) |
| The coverage object keys | `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:29` |
| The timeline event keys | `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:39` |
| The status enum | `gln-crates/stage3/verdict-log/src/model.rs:21-32` |
| The cause enum | `gln-crates/stage3/verdict-log/src/model.rs:85-129` |
| The status/cause cross-field rules | `gln-crates/stage3/verdict-log/src/model.rs:480-538` (`CheckRun::validate`) and `schema/verdict-log.run.v1.schema.json:72-120` |
| The schema identifier | `gln-crates/stage3/verdict-log/src/model.rs:13` (`SCHEMA`) |
| The string escaping rules the writer follows | `gln-crates/stage3/verdict-log/src/json.rs:225-244` (`write_escaped`) |

The transcription lives in `tests/contract.rs` as constants named
`REQUIRED_KEYS`, `ACCEPTED_KEYS`, `CANONICAL_ORDER`, `COVERAGE_KEYS`,
`TIMELINE_KEYS`, `STATUSES` and `CAUSES`.

## CheckRun field map

| verdict-log key | `WeightRun` source | Notes |
|---|---|---|
| `check` | constant `"weight-edit"` | the check label |
| `tool` | constant `"verdict-weight"` | |
| `tool_version` | `env!("CARGO_PKG_VERSION")` | |
| `started_at` | RFC 3339 of `started_ms` | `null` when `started_ms` is 0 (unknown) |
| `ended_at` | RFC 3339 of `ended_ms` | `null` when `ended_ms` is 0 (unknown) |
| `exit_code` | `null` | an edit window is not a process |
| `status` | `Accepted` → `pass`, `Rejected(_)` → `reject`, `NoVerdict(_)` → `no_verdict` | |
| `cause` | `null` for pass/reject; the published cause for no-verdict | `no_verdict` never carries `not_run` |
| `coverage` | `{checked, total, unit}` with `unit = "region_bytes"` | the schema requires `checked <= total`; a run that breaks it is rejected before emission |
| `peak_mem_bytes` | `null` | |
| `diagnostic` | `"{outcome detail}; {n} actor(s), {m} region(s)"` | free-form, non-empty |
| `artifact` | constant `"weight-journal"` | the evidence artifact the verdict was taken over |
| `artifact_digest` | `sha256:<hex>` of `journal_head` | `null` when the head is all zeros (no journal attached) |
| `timeline` | two events: `edit_window_opened` at `started_at`, `verdict` at `ended_at` | each event carries `at`, `event`, `detail` |
| `extensions` | `{ "verdict_weight": { … } }` | the single documented extension slot |

The extension slot, in its own fixed order:

| key | value |
|---|---|
| `session_id` | 64 lowercase hex characters |
| `journal_head` | 64 lowercase hex characters, or `null` when no journal is attached |
| `actors` | the actor ids, in the order the run lists them |
| `regions` | one `{offset, len, old_digest, new_digest}` per changed region, in the run's order |
| `outcome` | `accepted`, `rejected` or `no_verdict` |
| `reject_codes` | one `{code, label}` per rejection code; empty otherwise |
| `no_verdict_reason` | the reason label, or `null` |

## Why an edit window maps to one check run

The published schema describes a *run of a checker over an artifact*. An edit
window is exactly that: a checker (the reviewer or the harness that ran the
tests) over an artifact (the edited weights), with a coverage (bytes of region
checked) and a decision. The verdict-log lane already maps a journal run onto
the same shape; this crate maps the *decision* onto it, and adds the journal
head so the record identifies the bytes judged.

## Status mapping rules

1. `Accepted` → `pass`, `cause: null`.
2. `Rejected(codes)` → `reject`, `cause: null`, codes listed. A rejection
   with no code is rejected by the crate (`Error::RejectedWithoutCodes`): a
   refusal that does not say why is indistinguishable from a no-verdict.
3. `NoVerdict(why)` → `no_verdict` with the published cause `why` maps to.
   A no-verdict is never a rejection.

## Cause mapping

| `WhyNoVerdict` | published cause | why |
|---|---|---|
| `CoverageTooSmall` | `resource_limit` | the published taxonomy has no coverage-shortfall cause; `resource_limit` is the closest published entry, and the diagnostic names the real reason |
| `EvidenceMissing` | `broken_input` | the evidence needed to judge the edit was missing or unreadable |
| `UnsupportedConstruct` | `unsupported_construct` | a named construct in the edited region is unsupported |
| `ResourceLimit` | `resource_limit` | a time, memory or fuel budget ran out |
| `OperatorAbort` | `operator_abort` | an operator stopped the review before a verdict |

## The adapter

`adapter::FromWeightJournal` builds a `WeightRun` from a journal-shaped
summary. The summary types are defined locally so the dependency tree stays
empty; the mirrored layout is:

```text
region: offset (u64, big-endian) | len (u64, big-endian) | digest ([u8;32])
record: seq (u64) | actor (u32) | ts_ms (u64) | kind (u8) | old_digest | new_digest | regions[]
```

so a region slot is `REGION_LEN` (48) bytes and a record header is
`RECORD_HEADER_LEN` (21) bytes.

Rules the adapter enforces:

- a region with zero length is `Error::ZeroLengthRegion`;
- a region whose end offset overflows `u64` is
  `Error::RegionOffsetOverflow`;
- a region with no digest is `Error::MissingRegionDigest` — a record must not
  claim evidence it does not have;
- a single-region record whose region digest disagrees with the record digest
  is `Error::DigestMismatch` — the two describe the same bytes;
- a multi-region record may carry region-scoped digests that differ from the
  record digest, because the record digest covers all its regions together.

The run's region tuple is `(offset, len, old_digest, new_digest)` with the
record-scoped digest pair: the tuple has exactly two digest slots and the
record-scoped pair is the one the journal defines.

## Future composition edge

When the journal crate settles on a stable summary API, this adapter becomes a
one-way dependency (`weight_journal::Journal` → `WeightRun`) and the local
summary types go away. Nothing else in this crate changes: the record shape
does not depend on the journal, only the adapter does.
