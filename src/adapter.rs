//! Adapter from weight-journal-shaped evidence to a [`WeightRun`]
//!
//! The crate does not depend on `weight-journal` — that keeps the dependency
//! tree empty at 0.1.0 — so the summary types it reads are defined here,
//! locally, mirroring the journal's record layout. When the journal crate
//! settles on a stable summary API, this module becomes the one-way
//! composition edge (`weight_journal::Journal` -> [`WeightRun`]) and the
//! local types go away; nothing else in this crate changes.
//!
//! # Layout mirrored
//!
//! A journal record names the regions it touched. The local summary keeps
//! that shape and adds the digest of the bytes at each region, so the region
//! slot is laid out as:
//!
//! ```text
//! region: offset (u64, big-endian) | len (u64, big-endian) | digest ([u8;32])
//! ```
//!
//! That is [`REGION_LEN`] (48) bytes. A record header is
//! `seq (u64) | actor (u32) | ts_ms (u64) | kind (u8)`, which is
//! [`RECORD_HEADER_LEN`] (21) bytes.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::run::{ChangedRegion, Coverage, Outcome, WeightRun};

/// Size of one region slot in the mirrored layout: offset + len + digest.
pub const REGION_LEN: usize = 8 + 8 + 32;

/// Size of the header of one mirrored record: seq + actor + ts + kind.
pub const RECORD_HEADER_LEN: usize = 8 + 4 + 8 + 1;

/// What a journal record did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    /// The record describes a write.
    Write,
    /// The record describes a restore of previously written bytes.
    Restore,
    /// The record describes a synchronization between editors.
    Sync,
}

impl RecordKind {
    /// Canonical kind label.
    pub const fn as_str(self) -> &'static str {
        match self {
            RecordKind::Write => "write",
            RecordKind::Restore => "restore",
            RecordKind::Sync => "sync",
        }
    }
}

/// One region touched by a journal record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummaryRegion {
    /// Byte offset from the start of the tensor.
    pub offset: u64,
    /// Length in bytes.
    pub len: u64,
    /// SHA-256 of the bytes at this region after the record was applied.
    pub digest: [u8; 32],
}

/// One journal record, summarized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummaryRecord {
    /// Position in the journal (0-based append index).
    pub seq: u64,
    /// The editor that made the change.
    pub actor: u32,
    /// Physical timestamp in milliseconds since the Unix epoch.
    pub ts_ms: u64,
    /// What the record did.
    pub kind: RecordKind,
    /// SHA-256 of the bytes before the record was applied.
    pub old_digest: [u8; 32],
    /// SHA-256 of the bytes after the record was applied.
    pub new_digest: [u8; 32],
    /// The regions the record touched.
    pub regions: Vec<SummaryRegion>,
}

/// A journal run, summarized for the verdict layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalSummary {
    /// Identifier of the editing session.
    pub session_id: [u8; 32],
    /// Chain head of the journal; all zeros means "no journal".
    pub journal_head: [u8; 32],
    /// How much of the model the verdict was taken over.
    pub coverage: Coverage,
    /// Window start in milliseconds since the Unix epoch; 0 means unknown.
    pub started_ms: u64,
    /// Window end in milliseconds since the Unix epoch; 0 means unknown.
    pub ended_ms: u64,
    /// The journal records, in journal order.
    pub records: Vec<SummaryRecord>,
}

/// Builds a [`WeightRun`] from journal-shaped evidence.
pub trait FromWeightJournal {
    /// Build the run for `outcome` from the journal summary.
    fn from_journal(summary: &JournalSummary, outcome: Outcome) -> Result<WeightRun>;
}

impl FromWeightJournal for WeightRun {
    fn from_journal(summary: &JournalSummary, outcome: Outcome) -> Result<WeightRun> {
        let mut actors: Vec<u32> = Vec::new();
        let mut changed_regions: Vec<ChangedRegion> = Vec::new();
        let mut region_index = 0usize;

        for record in &summary.records {
            if !actors.contains(&record.actor) {
                actors.push(record.actor);
            }
            for region in &record.regions {
                if region.len == 0 {
                    return Err(Error::ZeroLengthRegion {
                        index: region_index,
                    });
                }
                if region.offset.checked_add(region.len).is_none() {
                    return Err(Error::RegionOffsetOverflow {
                        index: region_index,
                    });
                }
                if region.digest == [0u8; 32] {
                    return Err(Error::MissingRegionDigest {
                        index: region_index,
                    });
                }
                changed_regions.push((
                    region.offset,
                    region.len,
                    record.old_digest,
                    record.new_digest,
                ));
                region_index += 1;
            }
            if record.regions.len() == 1 {
                // A single-region record's region digest must be the record
                // digest: the two describe the same bytes. A disagreement
                // means the summary is inconsistent, and an inconsistent
                // summary must not become a verdict.
                if record.regions[0].digest != record.new_digest {
                    return Err(Error::DigestMismatch {
                        index: region_index - 1,
                    });
                }
            }
        }

        let run = WeightRun {
            session_id: summary.session_id,
            journal_head: summary.journal_head,
            actors,
            changed_regions,
            coverage: summary.coverage,
            outcome,
            started_ms: summary.started_ms,
            ended_ms: summary.ended_ms,
        };
        run.validate()?;
        Ok(run)
    }
}

impl WeightRun {
    /// Build a run from a journal summary. See [`FromWeightJournal`].
    pub fn from_journal_summary(summary: &JournalSummary, outcome: Outcome) -> Result<WeightRun> {
        <WeightRun as FromWeightJournal>::from_journal(summary, outcome)
    }
}
