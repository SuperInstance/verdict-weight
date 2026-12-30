//! Field-contract tests against the published `verdict-log/run/v1` schema.
//!
//! The lists below are transcribed from the reference crate in this
//! workspace (read-only reference; our crate does not depend on it). Each
//! constant names the file and line it was read from:
//!
//! - `REQUIRED_KEYS` — the 14 keys a check run must carry:
//!   `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:49`.
//! - `ACCEPTED_KEYS` — the 15 keys the reference parser accepts (the 14
//!   core keys plus the optional `extensions` slot):
//!   `gln-crates/stage3/verdict-log/src/model.rs:613-629` (`KEYS`).
//! - `CANONICAL_ORDER` — the order the reference writer emits them in:
//!   `gln-crates/stage3/verdict-log/src/model.rs:556-603`
//!   (`CheckRun::to_json_value`).
//! - `COVERAGE_KEYS` — `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:29`.
//! - `TIMELINE_KEYS` — `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:39`.
//! - `STATUSES` / `CAUSES` — the enums:
//!   `gln-crates/stage3/verdict-log/src/model.rs:21-32` and
//!   `gln-crates/stage3/verdict-log/src/model.rs:85-129`.
//! - The status/cause cross-field rules:
//!   `gln-crates/stage3/verdict-log/src/model.rs:480-538`
//!   (`CheckRun::validate`) and
//!   `gln-crates/stage3/verdict-log/schema/verdict-log.run.v1.schema.json:72-120`.

mod common;

use common::{golden_runs, parse, J};
use verdict_weight::WeightRun;

/// The 14 required core keys of a `verdict-log/run/v1` check run.
const REQUIRED_KEYS: [&str; 14] = [
    "check",
    "tool",
    "tool_version",
    "started_at",
    "ended_at",
    "exit_code",
    "status",
    "cause",
    "coverage",
    "peak_mem_bytes",
    "diagnostic",
    "artifact",
    "artifact_digest",
    "timeline",
];

/// The 15 keys the reference parser accepts.
const ACCEPTED_KEYS: [&str; 15] = [
    "check",
    "tool",
    "tool_version",
    "started_at",
    "ended_at",
    "exit_code",
    "status",
    "cause",
    "coverage",
    "peak_mem_bytes",
    "diagnostic",
    "artifact",
    "artifact_digest",
    "timeline",
    "extensions",
];

/// The canonical emission order of those keys.
const CANONICAL_ORDER: [&str; 15] = ACCEPTED_KEYS;

/// The keys of a coverage object.
const COVERAGE_KEYS: [&str; 3] = ["checked", "total", "unit"];

/// The keys of a timeline event.
const TIMELINE_KEYS: [&str; 3] = ["at", "event", "detail"];

/// The published status enum.
const STATUSES: [&str; 5] = ["pass", "reject", "no_verdict", "pending", "not_run"];

/// The published non-verdict cause enum.
const CAUSES: [&str; 7] = [
    "capacity",
    "version_skew",
    "unsupported_construct",
    "resource_limit",
    "broken_input",
    "not_run",
    "operator_abort",
];

fn record(run: &WeightRun) -> J {
    let text = run.to_verdict_record().expect("valid run");
    parse(&text).expect("record parses")
}

#[test]
fn record_carries_exactly_the_required_keys() {
    for run in golden_runs() {
        let doc = record(&run);
        let fields = doc.as_obj().expect("object");
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        for key in REQUIRED_KEYS {
            assert!(keys.contains(&key), "run is missing the required key {key}");
        }
        for key in &keys {
            assert!(
                ACCEPTED_KEYS.contains(key),
                "run carries the unknown top-level key {key}"
            );
        }
        assert_eq!(keys.len(), ACCEPTED_KEYS.len(), "unexpected key count");
    }
}

#[test]
fn keys_are_emitted_in_the_canonical_order() {
    for run in golden_runs() {
        let doc = record(&run);
        let keys: Vec<String> = doc
            .as_obj()
            .expect("object")
            .iter()
            .map(|(k, _)| k.clone())
            .collect();
        let expected: Vec<String> = CANONICAL_ORDER.iter().map(|k| String::from(*k)).collect();
        assert_eq!(keys, expected);
    }
}

#[test]
fn optional_values_are_null_and_never_absent() {
    for run in golden_runs() {
        let doc = record(&run);
        for key in [
            "started_at",
            "ended_at",
            "exit_code",
            "cause",
            "peak_mem_bytes",
        ] {
            assert!(doc.get(key).is_some(), "key {key} is absent");
        }
        assert_eq!(doc.get("exit_code"), Some(&J::Null));
        assert_eq!(doc.get("peak_mem_bytes"), Some(&J::Null));
    }
}

#[test]
fn status_and_cause_follow_the_published_rules() {
    for run in golden_runs() {
        let doc = record(&run);
        let status = doc.get("status").and_then(|v| v.as_str()).expect("status");
        assert!(STATUSES.contains(&status), "unknown status {status}");
        let cause = doc.get("cause").expect("cause key");
        match status {
            "pass" | "reject" | "pending" => {
                assert_eq!(cause, &J::Null, "status {status} must not carry a cause");
            }
            "no_verdict" => {
                let cause = cause.as_str().expect("no_verdict needs a cause");
                assert!(CAUSES.contains(&cause), "unknown cause {cause}");
                assert_ne!(cause, "not_run", "no_verdict cannot use cause not_run");
            }
            _ => {}
        }
    }
}

#[test]
fn coverage_has_the_published_shape() {
    for run in golden_runs() {
        let doc = record(&run);
        let coverage = doc.get("coverage").expect("coverage");
        let fields = coverage.as_obj().expect("coverage object");
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, COVERAGE_KEYS);
        let checked: u64 = coverage
            .get("checked")
            .and_then(|v| v.as_num())
            .expect("checked")
            .parse()
            .expect("integer");
        let total: u64 = coverage
            .get("total")
            .and_then(|v| v.as_num())
            .expect("total")
            .parse()
            .expect("integer");
        assert!(checked <= total, "coverage.checked exceeds coverage.total");
        let unit = coverage.get("unit").and_then(|v| v.as_str()).expect("unit");
        assert!(!unit.trim().is_empty());
    }
}

#[test]
fn timeline_events_have_the_published_shape() {
    for run in golden_runs() {
        let doc = record(&run);
        let timeline = doc
            .get("timeline")
            .expect("timeline")
            .as_arr()
            .expect("array");
        assert!(!timeline.is_empty(), "timeline must not be empty");
        for event in timeline {
            let keys: Vec<&str> = event
                .as_obj()
                .expect("event object")
                .iter()
                .map(|(k, _)| k.as_str())
                .collect();
            assert_eq!(keys, TIMELINE_KEYS);
            let name = event.get("event").and_then(|v| v.as_str()).expect("event");
            assert!(!name.is_empty());
            match event.get("at") {
                Some(J::Null) => {}
                Some(J::Str(at)) => assert!(is_rfc3339_utc(at), "bad timestamp {at}"),
                other => panic!("unexpected at value {other:?}"),
            }
        }
    }
}

#[test]
fn extensions_is_an_object_with_the_documented_slot() {
    for run in golden_runs() {
        let doc = record(&run);
        let extensions = doc.get("extensions").expect("extensions");
        let fields = extensions.as_obj().expect("extensions must be an object");
        assert_eq!(fields.len(), 1);
        let slot = extensions
            .get("verdict_weight")
            .expect("verdict_weight slot");
        let keys: Vec<&str> = slot
            .as_obj()
            .expect("slot object")
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(
            keys,
            [
                "session_id",
                "journal_head",
                "actors",
                "regions",
                "outcome",
                "reject_codes",
                "no_verdict_reason"
            ]
        );
    }
}

#[test]
fn identity_fields_are_non_empty_and_digests_follow_the_convention() {
    for run in golden_runs() {
        let doc = record(&run);
        for key in ["check", "tool", "tool_version"] {
            let value = doc.get(key).and_then(|v| v.as_str()).expect(key);
            assert!(!value.is_empty(), "{key} must not be empty");
        }
        match doc.get("artifact_digest") {
            Some(J::Null) => {}
            Some(J::Str(digest)) => {
                let hex = digest.strip_prefix("sha256:").expect("sha256 prefix");
                assert_eq!(hex.len(), 64);
                assert!(hex
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_uppercase()));
            }
            other => panic!("unexpected artifact_digest {other:?}"),
        }
    }
}

#[test]
fn emitted_record_is_compact_single_line() {
    for run in golden_runs() {
        let text = run.to_verdict_record().expect("valid run");
        assert!(!text.contains('\n'), "record must be a single line");
        assert!(text.starts_with('{') && text.ends_with('}'));
    }
}

/// A minimal RFC 3339 UTC shape check: `YYYY-MM-DDTHH:MM:SSZ`.
fn is_rfc3339_utc(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 20 {
        return false;
    }
    let digits_at = |positions: &[usize]| positions.iter().all(|p| b[*p].is_ascii_digit());
    digits_at(&[0, 1, 2, 3, 5, 6, 8, 9])
        && digits_at(&[11, 12, 14, 15, 17, 18])
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
}
