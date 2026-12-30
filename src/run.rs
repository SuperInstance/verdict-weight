//! The edit-window summary and its translation into a
//! `verdict-log/run/v1` record.
//!
//! [`WeightRun`] is the bridge type: it holds what a weight-edit window
//! knows (who edited, which byte ranges changed, how much of the model was
//! checked, what the verdict was) and knows how to say it in the published
//! record shape.
//!
//! # The emitted record
//!
//! The 14 core keys are always present, in the published canonical order:
//!
//! | key | value |
//! |---|---|
//! | `check` | the constant [`CHECK`] |
//! | `tool` | the constant [`TOOL`] |
//! | `tool_version` | this crate's version |
//! | `started_at` | RFC 3339 of `started_ms`, or `null` when `started_ms` is 0 |
//! | `ended_at` | RFC 3339 of `ended_ms`, or `null` when `ended_ms` is 0 |
//! | `exit_code` | `null` (an edit window is not a process) |
//! | `status` | `pass`, `reject` or `no_verdict` |
//! | `cause` | `null` for pass/reject, the published cause for no-verdict |
//! | `coverage` | `{checked, total, unit}` with `unit` = `region_bytes` |
//! | `peak_mem_bytes` | `null` |
//! | `diagnostic` | a one-line human summary |
//! | `artifact` | the constant [`ARTIFACT`] (the journal the verdict was taken over) |
//! | `artifact_digest` | `sha256:<hex>` of the journal head, or `null` when no journal is attached |
//! | `timeline` | two events: the window opening and the verdict |
//! | `extensions` | the `verdict_weight` slot: session, actors, regions, outcome |
//!
//! Key order is fixed and documented; see `docs/verdict-log-mapping.md`.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::json::Json;
use crate::sha256::hex_digest;
use crate::time::rfc3339_from_ms;

/// The schema identifier this crate emits.
pub const SCHEMA: &str = "verdict-log/run/v1";

/// The `check` label of every emitted record.
pub const CHECK: &str = "weight-edit";

/// The `tool` name of every emitted record.
pub const TOOL: &str = "verdict-weight";

/// The `tool_version` of every emitted record.
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The coverage unit: bytes of weight region that were checked.
pub const COVERAGE_UNIT: &str = "region_bytes";

/// The `artifact` name: the evidence journal the verdict was taken over.
///
/// The name is a convention shared with the `weight-journal` lane. This
/// crate does not depend on that crate; it only names the artifact whose
/// digest the record carries.
pub const ARTIFACT: &str = "weight-journal";

/// The extension slot key carrying the weight-specific evidence.
pub const EXTENSION_KEY: &str = "verdict_weight";

/// Rejection reason: the effect of the edit on the held-out measurement got
/// worse.
pub const REJECT_EFFECT_REGRESSED: u32 = 1;
/// Rejection reason: a held-out question regressed.
pub const REJECT_HELD_OUT_FAILED: u32 = 2;
/// Rejection reason: the edit was checked over too little of the model.
pub const REJECT_COVERAGE_TOO_SMALL: u32 = 3;
/// Rejection reason: the multiple-testing correction rejected the family.
pub const REJECT_FAMILY_REJECTED: u32 = 4;
/// Rejection reason: the control run was invalid, so the comparison is void.
pub const REJECT_CONTROL_INVALID: u32 = 5;

/// A human label for a rejection reason code.
///
/// Unknown codes are labelled `unknown_code` rather than rejected: the
/// numeric code is the contract, the label is a convenience.
pub fn reject_code_label(code: u32) -> &'static str {
    match code {
        REJECT_EFFECT_REGRESSED => "effect_regressed",
        REJECT_HELD_OUT_FAILED => "held_out_failed",
        REJECT_COVERAGE_TOO_SMALL => "coverage_too_small",
        REJECT_FAMILY_REJECTED => "family_rejected",
        REJECT_CONTROL_INVALID => "control_invalid",
        _ => "unknown_code",
    }
}

/// One changed weight region: `(offset, len, old_digest, new_digest)`.
///
/// `offset` and `len` are bytes from the start of the tensor; the digests
/// are SHA-256 over the bytes of the region before and after the edit.
pub type ChangedRegion = (u64, u64, [u8; 32], [u8; 32]);

/// How much of the model a verdict was taken over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coverage {
    /// Bytes of weight region the checker reached a decision about.
    pub checked: u64,
    /// Bytes of weight region in scope.
    pub total: u64,
}

/// The verdict of an edit window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The edit was accepted.
    Accepted,
    /// The edit was refused; the codes say why.
    Rejected(Vec<u32>),
    /// No verdict was reached; the reason says why not.
    NoVerdict(WhyNoVerdict),
}

/// Why an edit window produced no verdict.
///
/// Each reason maps onto one of the published non-verdict causes. The
/// published taxonomy has no "the check covered too little" entry, so
/// [`WhyNoVerdict::CoverageTooSmall`] maps to `resource_limit` — the
/// closest published cause — and says so in the record's diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNoVerdict {
    /// The check covered less of the model than the policy requires.
    CoverageTooSmall,
    /// The journal evidence needed to judge the edit was missing.
    EvidenceMissing,
    /// A construct or feature in the edited region is not supported.
    UnsupportedConstruct,
    /// A time, memory or fuel budget ran out before a verdict.
    ResourceLimit,
    /// An operator stopped the review before it produced a verdict.
    OperatorAbort,
}

impl WhyNoVerdict {
    /// Canonical reason label.
    pub const fn as_str(self) -> &'static str {
        match self {
            WhyNoVerdict::CoverageTooSmall => "coverage_too_small",
            WhyNoVerdict::EvidenceMissing => "evidence_missing",
            WhyNoVerdict::UnsupportedConstruct => "unsupported_construct",
            WhyNoVerdict::ResourceLimit => "resource_limit",
            WhyNoVerdict::OperatorAbort => "operator_abort",
        }
    }

    /// The published `verdict-log/run/v1` cause this reason maps to.
    pub const fn cause(self) -> &'static str {
        match self {
            WhyNoVerdict::CoverageTooSmall => "resource_limit",
            WhyNoVerdict::EvidenceMissing => "broken_input",
            WhyNoVerdict::UnsupportedConstruct => "unsupported_construct",
            WhyNoVerdict::ResourceLimit => "resource_limit",
            WhyNoVerdict::OperatorAbort => "operator_abort",
        }
    }
}

/// One live weight-edit window, summarized for verdict purposes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightRun {
    /// Identifier of the editing session this window belongs to.
    pub session_id: [u8; 32],
    /// Chain head of the evidence journal; all zeros when no journal is
    /// attached.
    pub journal_head: [u8; 32],
    /// The actors that edited weights in this window.
    pub actors: Vec<u32>,
    /// The regions that changed: `(offset, len, old_digest, new_digest)`.
    pub changed_regions: Vec<ChangedRegion>,
    /// How much of the model the verdict was taken over.
    pub coverage: Coverage,
    /// The verdict.
    pub outcome: Outcome,
    /// Window start, in milliseconds since the Unix epoch; 0 means unknown.
    pub started_ms: u64,
    /// Window end, in milliseconds since the Unix epoch; 0 means unknown.
    pub ended_ms: u64,
}

impl WeightRun {
    /// Check the run for internal consistency.
    ///
    /// The rules are structural, never statistical: a run either describes
    /// an edit window or it does not.
    pub fn validate(&self) -> Result<()> {
        if self.actors.is_empty() && !self.changed_regions.is_empty() {
            return Err(Error::NoActorsWithChanges {
                regions: self.changed_regions.len(),
            });
        }
        if self.coverage.checked > self.coverage.total {
            return Err(Error::CoverageCheckedExceedsTotal {
                checked: self.coverage.checked,
                total: self.coverage.total,
            });
        }
        if self.started_ms != 0 && self.ended_ms != 0 && self.ended_ms < self.started_ms {
            return Err(Error::TimestampOrder {
                started_ms: self.started_ms,
                ended_ms: self.ended_ms,
            });
        }
        if let Outcome::Rejected(codes) = &self.outcome {
            if codes.is_empty() {
                return Err(Error::RejectedWithoutCodes);
            }
        }
        for (index, region) in self.changed_regions.iter().enumerate() {
            let (offset, len, _, _) = region;
            if *len == 0 {
                return Err(Error::ZeroLengthRegion { index });
            }
            if offset.checked_add(*len).is_none() {
                return Err(Error::RegionOffsetOverflow { index });
            }
        }
        Ok(())
    }

    /// The number of distinct actors named by the run.
    pub fn distinct_actors(&self) -> usize {
        let mut seen: Vec<u32> = Vec::new();
        for actor in &self.actors {
            if !seen.contains(actor) {
                seen.push(*actor);
            }
        }
        seen.len()
    }

    /// The record as a JSON value in the published shape.
    pub fn to_verdict_value(&self) -> Result<Json> {
        self.validate()?;

        let started_at = timestamp(self.started_ms);
        let ended_at = timestamp(self.ended_ms);
        let outcome_detail = self.outcome_detail();

        let (status, cause) = match &self.outcome {
            Outcome::Accepted => ("pass", None),
            Outcome::Rejected(_) => ("reject", None),
            Outcome::NoVerdict(why) => ("no_verdict", Some(why.cause())),
        };

        let actors = self.distinct_actors();
        let regions = self.changed_regions.len();
        let diagnostic = format!(
            "{}; {} actor(s), {} region(s)",
            outcome_detail, actors, regions
        );

        let coverage = Json::obj(vec![
            ("checked", Json::UInt(self.coverage.checked)),
            ("total", Json::UInt(self.coverage.total)),
            ("unit", Json::string(COVERAGE_UNIT)),
        ]);

        let timeline = Json::Array(vec![
            Json::obj(vec![
                ("at", opt_string(started_at.clone())),
                ("event", Json::string("edit_window_opened")),
                (
                    "detail",
                    Json::string(format!("{} actor(s), {} region(s)", actors, regions)),
                ),
            ]),
            Json::obj(vec![
                ("at", opt_string(ended_at.clone())),
                ("event", Json::string("verdict")),
                ("detail", Json::string(outcome_detail.clone())),
            ]),
        ]);

        let extensions = Json::obj(vec![(
            EXTENSION_KEY,
            Json::obj(vec![
                ("session_id", Json::string(hex32(&self.session_id))),
                (
                    "journal_head",
                    match self.journal_head == [0u8; 32] {
                        true => Json::Null,
                        false => Json::string(hex32(&self.journal_head)),
                    },
                ),
                (
                    "actors",
                    Json::Array(self.actors.iter().map(|a| Json::UInt(*a as u64)).collect()),
                ),
                (
                    "regions",
                    Json::Array(
                        self.changed_regions
                            .iter()
                            .map(|(offset, len, old, new)| {
                                Json::obj(vec![
                                    ("offset", Json::UInt(*offset)),
                                    ("len", Json::UInt(*len)),
                                    ("old_digest", Json::string(hex32(old))),
                                    ("new_digest", Json::string(hex32(new))),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("outcome", Json::string(self.outcome_label())),
                ("reject_codes", self.reject_codes_value()),
                (
                    "no_verdict_reason",
                    match &self.outcome {
                        Outcome::NoVerdict(why) => Json::string(why.as_str()),
                        _ => Json::Null,
                    },
                ),
            ]),
        )]);

        Ok(Json::obj(vec![
            ("check", Json::string(CHECK)),
            ("tool", Json::string(TOOL)),
            ("tool_version", Json::string(TOOL_VERSION)),
            ("started_at", opt_string(started_at)),
            ("ended_at", opt_string(ended_at)),
            ("exit_code", Json::Null),
            ("status", Json::string(status)),
            ("cause", opt_string(cause.map(String::from))),
            ("coverage", coverage),
            ("peak_mem_bytes", Json::Null),
            ("diagnostic", Json::string(diagnostic)),
            ("artifact", Json::string(ARTIFACT)),
            (
                "artifact_digest",
                match self.journal_head == [0u8; 32] {
                    true => Json::Null,
                    false => Json::string(format!("sha256:{}", hex32(&self.journal_head))),
                },
            ),
            ("timeline", timeline),
            ("extensions", extensions),
        ]))
    }

    /// The record as compact JSON text: one JSONL line.
    pub fn to_verdict_record(&self) -> Result<String> {
        Ok(self.to_verdict_value()?.to_compact())
    }

    /// The outcome label used in the extension slot.
    pub fn outcome_label(&self) -> &'static str {
        match &self.outcome {
            Outcome::Accepted => "accepted",
            Outcome::Rejected(_) => "rejected",
            Outcome::NoVerdict(_) => "no_verdict",
        }
    }

    /// The one-line human summary of the outcome.
    pub fn outcome_detail(&self) -> String {
        match &self.outcome {
            Outcome::Accepted => String::from("accepted"),
            Outcome::Rejected(codes) => {
                let listed: Vec<String> = codes
                    .iter()
                    .map(|c| format!("{} ({})", c, reject_code_label(*c)))
                    .collect();
                format!("rejected: codes {}", listed.join(", "))
            }
            Outcome::NoVerdict(why) => format!("no verdict: {}", why.as_str()),
        }
    }

    fn reject_codes_value(&self) -> Json {
        match &self.outcome {
            Outcome::Rejected(codes) => Json::Array(
                codes
                    .iter()
                    .map(|c| {
                        Json::obj(vec![
                            ("code", Json::UInt(*c as u64)),
                            ("label", Json::string(reject_code_label(*c))),
                        ])
                    })
                    .collect(),
            ),
            _ => Json::Array(Vec::new()),
        }
    }
}

/// Emit a run as JSONL: one compact record per line, trailing newline.
pub fn to_jsonl(runs: &[WeightRun]) -> Result<String> {
    let mut out = String::new();
    for run in runs {
        out.push_str(&run.to_verdict_record()?);
        out.push('\n');
    }
    Ok(out)
}

fn timestamp(ms: u64) -> Option<String> {
    match ms {
        0 => None,
        _ => Some(rfc3339_from_ms(ms)),
    }
}

fn opt_string(value: Option<String>) -> Json {
    match value {
        Some(v) => Json::Str(v),
        None => Json::Null,
    }
}

/// Lowercase hexadecimal form of a 32-byte digest.
pub fn hex32(bytes: &[u8; 32]) -> String {
    let mut hex = [0u8; 64];
    hex_digest(&mut hex, bytes);
    let mut s = String::with_capacity(64);
    for b in hex.iter() {
        s.push(*b as char);
    }
    s
}
