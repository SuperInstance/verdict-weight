//! Typed errors for malformed or internally inconsistent runs.
//!
//! Every variant is a *structural* problem with the input: the crate never
//! invents a verdict for a run it cannot describe. Note that there is no
//! "bad utf8" variant: every string in this crate's public surface is a
//! `String`, so text is already valid UTF-8 by construction.

use core::fmt;

/// Result alias used throughout the crate.
pub type Result<T> = core::result::Result<T, Error>;

/// A run that cannot be turned into a verdict record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// The run names no actor but records at least one changed region.
    ///
    /// A changed region with no actor is an inconsistency, not an empty
    /// window: somebody changed bytes and the record does not say who.
    NoActorsWithChanges {
        /// Number of changed regions in the offending run.
        regions: usize,
    },
    /// `coverage.checked` exceeds `coverage.total`.
    ///
    /// The published schema requires `checked <= total`; emitting a record
    /// that breaks the invariant would produce an invalid document.
    CoverageCheckedExceedsTotal {
        /// Units checked.
        checked: u64,
        /// Units in scope.
        total: u64,
    },
    /// The run ends before it starts.
    TimestampOrder {
        /// Start time in milliseconds since the Unix epoch.
        started_ms: u64,
        /// End time in milliseconds since the Unix epoch.
        ended_ms: u64,
    },
    /// A rejection names no reason code.
    ///
    /// A verdict that refuses an edit must say why; an empty code list is
    /// silently indistinguishable from "no verdict".
    RejectedWithoutCodes,
    /// A changed region has zero length.
    ZeroLengthRegion {
        /// Index of the offending region in the run.
        index: usize,
    },
    /// A changed region's end offset overflows `u64`.
    RegionOffsetOverflow {
        /// Index of the offending region in the run.
        index: usize,
    },
    /// A journal region carries no digest.
    ///
    /// The adapter boundary rejects a region whose bytes are not hashed, so a
    /// record never claims evidence it does not have.
    MissingRegionDigest {
        /// Index of the offending region in the summary.
        index: usize,
    },
    /// A single-region journal record's region digest disagrees with the
    /// record digest.
    DigestMismatch {
        /// Index of the offending region in the summary.
        index: usize,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoActorsWithChanges { regions } => write!(
                f,
                "run records {regions} changed region(s) but names no actor"
            ),
            Error::CoverageCheckedExceedsTotal { checked, total } => write!(
                f,
                "coverage.checked ({checked}) exceeds coverage.total ({total})"
            ),
            Error::TimestampOrder {
                started_ms,
                ended_ms,
            } => write!(
                f,
                "run ends at {ended_ms} ms before it starts at {started_ms} ms"
            ),
            Error::RejectedWithoutCodes => {
                write!(f, "rejection carries no reason code")
            }
            Error::ZeroLengthRegion { index } => {
                write!(f, "changed region {index} has zero length")
            }
            Error::RegionOffsetOverflow { index } => {
                write!(f, "changed region {index} end offset overflows u64")
            }
            Error::MissingRegionDigest { index } => {
                write!(f, "journal region {index} carries no digest")
            }
            Error::DigestMismatch { index } => write!(
                f,
                "journal region {index} digest disagrees with the record digest"
            ),
        }
    }
}
