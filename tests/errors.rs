//! The error taxonomy: every malformed or inconsistent run has a
//! typed error, and the crate never invents a verdict for one.

mod common;

use common::run;
use verdict_weight::{Coverage, Error, Outcome, WeightRun, WhyNoVerdict};

#[test]
fn changes_without_an_actor_are_inconsistent() {
    let bad = run(
        b'S',
        b'H',
        Vec::new(),
        vec![(0, 16, 1, 2)],
        (16, 16),
        Outcome::Accepted,
        0,
        0,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::NoActorsWithChanges { regions: 1 }
    );
}

#[test]
fn coverage_may_not_exceed_the_total() {
    let bad = run(
        b'S',
        b'H',
        vec![1],
        vec![(0, 16, 1, 2)],
        (32, 16),
        Outcome::Accepted,
        0,
        0,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::CoverageCheckedExceedsTotal {
            checked: 32,
            total: 16
        }
    );
}

#[test]
fn a_run_may_not_end_before_it_starts() {
    let bad = run(
        b'S',
        b'H',
        vec![1],
        vec![(0, 16, 1, 2)],
        (16, 16),
        Outcome::Accepted,
        2_000,
        1_000,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::TimestampOrder {
            started_ms: 2_000,
            ended_ms: 1_000
        }
    );
}

#[test]
fn a_rejection_must_name_a_code() {
    let bad = run(
        b'S',
        b'H',
        vec![1],
        vec![(0, 16, 1, 2)],
        (16, 16),
        Outcome::Rejected(Vec::new()),
        0,
        0,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::RejectedWithoutCodes
    );
}

#[test]
fn a_region_may_not_be_empty() {
    let bad = run(
        b'S',
        b'H',
        vec![1],
        vec![(0, 0, 1, 2)],
        (16, 16),
        Outcome::Accepted,
        0,
        0,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::ZeroLengthRegion { index: 0 }
    );
}

#[test]
fn a_region_end_offset_may_not_overflow() {
    let bad = run(
        b'S',
        b'H',
        vec![1],
        vec![(u64::MAX, 2, 1, 2)],
        (16, 16),
        Outcome::Accepted,
        0,
        0,
    );
    assert_eq!(
        bad.to_verdict_record().unwrap_err(),
        Error::RegionOffsetOverflow { index: 0 }
    );
}

#[test]
fn an_empty_window_is_consistent() {
    let empty = WeightRun {
        session_id: [1u8; 32],
        journal_head: [0u8; 32],
        actors: Vec::new(),
        changed_regions: Vec::new(),
        coverage: Coverage {
            checked: 0,
            total: 0,
        },
        outcome: Outcome::Accepted,
        started_ms: 0,
        ended_ms: 0,
    };
    let text = empty.to_verdict_record().expect("empty window is valid");
    let doc = common::parse(&text).expect("record parses");
    assert_eq!(doc.get("started_at"), Some(&common::J::Null));
    assert_eq!(doc.get("ended_at"), Some(&common::J::Null));
    assert_eq!(doc.get("artifact_digest"), Some(&common::J::Null));
}

#[test]
fn every_no_verdict_reason_maps_to_a_published_cause() {
    let reasons = [
        WhyNoVerdict::CoverageTooSmall,
        WhyNoVerdict::EvidenceMissing,
        WhyNoVerdict::UnsupportedConstruct,
        WhyNoVerdict::ResourceLimit,
        WhyNoVerdict::OperatorAbort,
    ];
    for reason in reasons {
        let r = run(
            b'S',
            b'H',
            vec![1],
            vec![(0, 16, 1, 2)],
            (16, 16),
            Outcome::NoVerdict(reason),
            0,
            0,
        );
        let text = r.to_verdict_record().expect("valid run");
        let doc = common::parse(&text).expect("record parses");
        assert_eq!(
            doc.get("status").and_then(|v| v.as_str()),
            Some("no_verdict")
        );
        let cause = doc.get("cause").and_then(|v| v.as_str()).expect("cause");
        assert!(!cause.is_empty());
        assert_ne!(cause, "not_run");
    }
}
