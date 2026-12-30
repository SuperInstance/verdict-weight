//! Golden JSONL: byte-for-byte comparison against the pinned fixture file,
//! and the file's SHA-256 pinned as a constant.
//!
//! The digest is computed with this crate's own SHA-256 implementation
//! (`verdict_weight::sha256`), so the pin is self-contained: if the emitted
//! bytes move by a single bit, the digest moves and this test fails.

mod common;

use std::path::PathBuf;

use common::golden_runs;
use verdict_weight::run::to_jsonl;
use verdict_weight::sha256::sha256_hex;

/// The pinned SHA-256 of `tests/golden/verdict-weight.golden.jsonl`.
const GOLDEN_SHA256: &str = "26c9f388efaf5528a61361d281981aa385e0bc8b600ee23b69c773caf1631fa5";

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/verdict-weight.golden.jsonl")
}

/// The JSONL text the fixtures must produce.
pub fn golden_text() -> String {
    to_jsonl(&golden_runs()).expect("fixtures are valid runs")
}

#[test]
fn golden_file_matches_the_emitted_records() {
    let path = golden_path();
    let expected = golden_text();
    let actual = std::fs::read_to_string(&path).expect("golden file is present");
    assert_eq!(
        actual, expected,
        "emitted records differ from the golden fixture file"
    );
}

#[test]
fn golden_file_digest_is_pinned() {
    let path = golden_path();
    let bytes = std::fs::read(&path).expect("golden file is present");
    assert_eq!(
        sha256_hex(&bytes),
        GOLDEN_SHA256,
        "golden file digest moved"
    );
}

#[test]
fn golden_file_has_one_line_per_fixture() {
    let text = golden_text();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), golden_runs().len());
    assert!(text.ends_with('\n'), "JSONL must end with a newline");
    for line in &lines {
        assert!(!line.is_empty());
        let doc = common::parse(line).expect("each line is a JSON object");
        assert_eq!(doc.as_obj().expect("object").len(), 15);
    }
}

#[test]
fn emission_is_byte_identical_across_repeats() {
    let first = golden_text();
    for _ in 0..5 {
        assert_eq!(golden_text(), first);
    }
}

/// Regenerate the golden file. Ignored by default; run it deliberately:
///
/// ```sh
/// cargo test --test golden -- --ignored regenerate_golden_file
/// ```
#[test]
#[ignore = "regenerates the golden fixture file on purpose"]
fn regenerate_golden_file() {
    let path = golden_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("golden directory");
    }
    std::fs::write(&path, golden_text()).expect("golden file written");
    eprintln!(
        "GOLDEN-SHA256 {}",
        sha256_hex(&std::fs::read(&path).unwrap())
    );
}
