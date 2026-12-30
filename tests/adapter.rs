//! The weight-journal adapter: journal-shaped evidence in, a
//! [`WeightRun`] out, with typed errors for inconsistent evidence.

mod common;

use common::digest_of;
use verdict_weight::{
    Coverage, Error, JournalSummary, Outcome, RecordKind, SummaryRecord, SummaryRegion, WeightRun,
};

fn summary() -> JournalSummary {
    JournalSummary {
        session_id: digest_of(b'S'),
        journal_head: digest_of(b'H'),
        coverage: Coverage {
            checked: 2048,
            total: 8192,
        },
        started_ms: 1_700_000_000_000,
        ended_ms: 1_700_000_000_500,
        records: vec![
            SummaryRecord {
                seq: 0,
                actor: 7,
                ts_ms: 1_700_000_000_100,
                kind: RecordKind::Write,
                old_digest: digest_of(1),
                new_digest: digest_of(2),
                regions: vec![SummaryRegion {
                    offset: 0,
                    len: 1024,
                    digest: digest_of(2),
                }],
            },
            SummaryRecord {
                seq: 1,
                actor: 8,
                ts_ms: 1_700_000_000_200,
                kind: RecordKind::Write,
                old_digest: digest_of(3),
                new_digest: digest_of(6),
                regions: vec![
                    SummaryRegion {
                        offset: 1024,
                        len: 512,
                        digest: digest_of(4),
                    },
                    SummaryRegion {
                        offset: 1536,
                        len: 512,
                        digest: digest_of(5),
                    },
                ],
            },
        ],
    }
}

#[test]
fn summary_becomes_a_run() {
    let run = WeightRun::from_journal_summary(&summary(), Outcome::Accepted).expect("valid");
    assert_eq!(run.actors, vec![7, 8]);
    assert_eq!(run.changed_regions.len(), 3);
    assert_eq!(run.changed_regions[0].0, 0);
    assert_eq!(run.changed_regions[0].1, 1024);
    assert_eq!(run.changed_regions[0].2, digest_of(1));
    assert_eq!(run.changed_regions[0].3, digest_of(2));
    assert_eq!(run.changed_regions[2].0, 1536);
    assert_eq!(run.changed_regions[2].1, 512);
    assert_eq!(run.session_id, digest_of(b'S'));
    assert_eq!(run.journal_head, digest_of(b'H'));
}

#[test]
fn converted_run_emits_a_record() {
    let run = WeightRun::from_journal_summary(&summary(), Outcome::Accepted).expect("valid");
    let text = run.to_verdict_record().expect("valid run");
    let doc = common::parse(&text).expect("record parses");
    assert_eq!(doc.get("status").and_then(|v| v.as_str()), Some("pass"));
    let slot = doc.get("extensions").expect("extensions");
    let weight = slot.get("verdict_weight").expect("slot");
    let actors = weight
        .get("actors")
        .expect("actors")
        .as_arr()
        .expect("array");
    assert_eq!(actors.len(), 2);
    assert_eq!(actors[0].as_num(), Some("7"));
    assert_eq!(actors[1].as_num(), Some("8"));
}

#[test]
fn conversion_is_deterministic() {
    let a = WeightRun::from_journal_summary(&summary(), Outcome::Accepted).expect("valid");
    let b = WeightRun::from_journal_summary(&summary(), Outcome::Accepted).expect("valid");
    assert_eq!(a, b);
    assert_eq!(
        a.to_verdict_record().expect("valid"),
        b.to_verdict_record().expect("valid")
    );
}

#[test]
fn a_region_without_a_digest_is_rejected() {
    let mut s = summary();
    s.records[0].regions[0].digest = [0u8; 32];
    assert_eq!(
        WeightRun::from_journal_summary(&s, Outcome::Accepted).unwrap_err(),
        Error::MissingRegionDigest { index: 0 }
    );
}

#[test]
fn a_zero_length_region_is_rejected() {
    let mut s = summary();
    s.records[0].regions[0].len = 0;
    assert_eq!(
        WeightRun::from_journal_summary(&s, Outcome::Accepted).unwrap_err(),
        Error::ZeroLengthRegion { index: 0 }
    );
}

#[test]
fn an_overflowing_region_is_rejected() {
    let mut s = summary();
    s.records[0].regions[0].offset = u64::MAX;
    s.records[0].regions[0].len = 2;
    assert_eq!(
        WeightRun::from_journal_summary(&s, Outcome::Accepted).unwrap_err(),
        Error::RegionOffsetOverflow { index: 0 }
    );
}

#[test]
fn a_single_region_record_must_agree_with_its_digest() {
    let mut s = summary();
    s.records[0].regions[0].digest = digest_of(99);
    assert_eq!(
        WeightRun::from_journal_summary(&s, Outcome::Accepted).unwrap_err(),
        Error::DigestMismatch { index: 0 }
    );
}

#[test]
fn a_multi_region_record_may_carry_region_scoped_digests() {
    let mut s = summary();
    s.records[1].regions[0].digest = digest_of(77);
    let run = WeightRun::from_journal_summary(&s, Outcome::Accepted).expect("valid");
    assert_eq!(run.changed_regions.len(), 3);
}
