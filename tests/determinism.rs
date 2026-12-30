//! Determinism: the same run always produces the same bytes.
//!
//! The pinned digest below is the same value pinned in `tests/golden.rs` for
//! the golden file. Because both the debug and the release test runs assert
//! it, a build-mode difference in the emitted bytes fails the suite.

mod common;

use common::golden_runs;
use verdict_weight::run::to_jsonl;
use verdict_weight::sha256::sha256_hex;

/// The pinned SHA-256 of the golden JSONL text.
const GOLDEN_SHA256: &str = "26c9f388efaf5528a61361d281981aa385e0bc8b600ee23b69c773caf1631fa5";

#[test]
fn golden_text_digest_is_pinned() {
    let text = to_jsonl(&golden_runs()).expect("fixtures are valid runs");
    assert_eq!(
        sha256_hex(text.as_bytes()),
        GOLDEN_SHA256,
        "the emitted bytes moved"
    );
}

#[test]
fn repeated_emission_is_byte_identical() {
    let runs = golden_runs();
    let first = to_jsonl(&runs).expect("fixtures are valid runs");
    for _ in 0..25 {
        assert_eq!(to_jsonl(&runs).expect("fixtures are valid runs"), first);
    }
}

#[test]
fn equal_runs_emit_equal_bytes() {
    let runs = golden_runs();
    let twin = golden_runs();
    assert_eq!(runs, twin);
    for (a, b) in runs.iter().zip(twin.iter()) {
        assert_eq!(
            a.to_verdict_record().expect("valid run"),
            b.to_verdict_record().expect("valid run")
        );
    }
}

#[test]
fn region_order_is_preserved_in_the_record() {
    let runs = golden_runs();
    let run = &runs[8]; // the multi-actor, six-region fixture
    let text = run.to_verdict_record().expect("valid run");
    let doc = common::parse(&text).expect("record parses");
    let slot = doc.get("extensions").expect("extensions");
    let weight = slot.get("verdict_weight").expect("slot");
    let regions = weight
        .get("regions")
        .expect("regions")
        .as_arr()
        .expect("array");
    assert_eq!(regions.len(), run.changed_regions.len());
    for (index, (offset, len, _, _)) in run.changed_regions.iter().enumerate() {
        let region = &regions[index];
        assert_eq!(
            region.get("offset").and_then(|v| v.as_num()),
            Some(offset.to_string().as_str())
        );
        assert_eq!(
            region.get("len").and_then(|v| v.as_num()),
            Some(len.to_string().as_str())
        );
    }
}
