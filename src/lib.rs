//! `verdict-weight`: turn "an edit window happened" into "a reviewable
//! verdict record".
//!
//! A live weight edit leaves two kinds of evidence behind: a *journal* that
//! says which bytes changed, and a *decision* that says whether the change
//! was acceptable. This crate joins them. It takes a [`WeightRun`] — the
//! summary of one edit window (who edited, which regions changed, how much of
//! the model was checked, what the verdict was) — and emits a record shaped
//! exactly like the published `verdict-log/run/v1` `CheckRun`, so an audit
//! reader can ask "which bytes was this verdict about?" and get an answer.
//!
//! # What the crate does
//!
//! - [`WeightRun`]: the edit-window summary: session id, journal head, actors,
//!   changed regions, coverage, outcome and wall-clock bounds.
//! - [`WeightRun::to_verdict_record`]: emits the record as a compact JSON
//!   object with the 14 core `verdict-log/run/v1` keys in the published
//!   canonical order, plus the documented `extensions` slot.
//! - [`json`]: a hand-rolled JSON value and writer. No `serde`, no
//!   dependencies; string escaping matches the published writer byte for byte.
//! - [`adapter`]: a weight-journal-shaped summary adapter that builds a
//!   [`WeightRun`] from journal evidence without depending on the
//!   `weight-journal` crate.
//! - [`sha256`]: SHA-256 (FIPS 180-4), used for digests and for the golden
//!   file pins.
//!
//! # Determinism
//!
//! The same run always produces the same bytes. There is no map iteration, no
//! floating point, no locale and no clock inside the emitter: the record is a
//! pure function of the run. Debug and release builds produce identical
//! output, and the golden JSONL file in `tests/golden/` is pinned by its
//! SHA-256 so a drift fails the suite.
//!
//! # What the crate does not do
//!
//! It does not check weights, run evaluations, sign records or validate
//! against a JSON Schema implementation (the crate has zero dependencies).
//! The field contract is the published schema; see
//! `docs/verdict-log-mapping.md` for the field-by-field table and its
//! provenance.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

pub mod adapter;
pub mod error;
pub mod json;
pub mod run;
pub mod sha256;
pub mod time;

pub use adapter::{FromWeightJournal, JournalSummary, RecordKind, SummaryRecord, SummaryRegion};
pub use error::{Error, Result};
pub use json::Json;
pub use run::{
    ChangedRegion, Coverage, Outcome, WeightRun, WhyNoVerdict, CHECK, COVERAGE_UNIT, SCHEMA, TOOL,
    TOOL_VERSION,
};
pub use time::rfc3339_from_ms;
