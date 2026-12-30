//! The escaping table: every control character, the quote, the backslash
//! and non-ASCII text must survive a write/parse-back round trip.
//!
//! The reader is the mini parser in `tests/common/mod.rs`, so the test does
//! not trust the writer: it writes, reads, and compares the strings.

mod common;

use common::parse;
use verdict_weight::json::Json;

fn backslash() -> char {
    char::from(0x5cu8)
}

/// The escape the writer must produce for a control character.
fn expected_escape(code: u32) -> String {
    match code {
        0x08 => format!("{}b", backslash()),
        0x09 => format!("{}t", backslash()),
        0x0a => format!("{}n", backslash()),
        0x0c => format!("{}f", backslash()),
        0x0d => format!("{}r", backslash()),
        _ => format!("{}u{:04x}", backslash(), code),
    }
}

/// Write one string as a JSON document and read it back.
fn roundtrip(value: &str) -> String {
    let doc = Json::obj(vec![("t", Json::string(value))]);
    let text = doc.to_compact();
    let parsed = parse(&text).expect("written document parses");
    parsed
        .get("t")
        .and_then(|v| v.as_str())
        .expect("string field")
        .to_string()
}

#[test]
fn every_control_character_roundtrips() {
    for code in 0u32..0x20 {
        let c = char::from_u32(code).expect("control character");
        let mut value = String::new();
        value.push(c);
        assert_eq!(
            roundtrip(&value),
            value,
            "control character {code} did not round trip"
        );
    }
}

#[test]
fn control_characters_use_the_documented_escapes() {
    for code in 0u32..0x20 {
        let c = char::from_u32(code).expect("control character");
        let mut value = String::new();
        value.push(c);
        let doc = Json::obj(vec![("t", Json::string(value))]);
        let text = doc.to_compact();
        let needle = expected_escape(code);
        assert!(
            text.contains(&needle),
            "control character {code} did not use the escape {needle}: {text}"
        );
    }
}

#[test]
fn quote_and_backslash_roundtrip() {
    let value = "a\"b\\c";
    let doc = Json::obj(vec![("t", Json::string(value))]);
    let text = doc.to_compact();
    let mut expected = String::new();
    expected.push('{');
    expected.push('"');
    expected.push('t');
    expected.push('"');
    expected.push(':');
    expected.push('"');
    expected.push('a');
    expected.push(backslash());
    expected.push('"');
    expected.push('b');
    expected.push(backslash());
    expected.push(backslash());
    expected.push('c');
    expected.push('"');
    expected.push('}');
    assert_eq!(text, expected);
    assert_eq!(roundtrip(value), value);
}

#[test]
fn non_ascii_passes_through_unchanged() {
    let value: String = ["caf\u{e9}", "\u{65e5}\u{672c}\u{8a9e}", "\u{1f30d}"]
        .iter()
        .flat_map(|s| s.chars())
        .collect();
    let doc = Json::obj(vec![("t", Json::string(value.clone()))]);
    let text = doc.to_compact();
    // Non-ASCII is not escaped: the UTF-8 bytes are copied verbatim.
    assert!(text.contains(&value));
    assert_eq!(roundtrip(&value), value);
}

#[test]
fn kitchen_sink_roundtrips() {
    let mut value = String::new();
    for code in 0u32..0x20 {
        value.push(char::from_u32(code).expect("control character"));
    }
    value.push('"');
    value.push('\\');
    value.push('\u{1f600}');
    value.push('\u{00e9}');
    assert_eq!(roundtrip(&value), value);
}

#[test]
fn emitted_records_contain_no_raw_control_characters() {
    for run in common::golden_runs() {
        let text = run.to_verdict_record().expect("valid run");
        for ch in text.chars() {
            assert!(
                (ch as u32) >= 0x20,
                "record contains a raw control character"
            );
        }
    }
}

#[test]
fn parse_back_of_a_record_matches_the_record() {
    for run in common::golden_runs() {
        let text = run.to_verdict_record().expect("valid run");
        let doc = parse(&text).expect("record parses");
        assert_eq!(
            doc.get("tool").and_then(|v| v.as_str()),
            Some("verdict-weight")
        );
    }
}
