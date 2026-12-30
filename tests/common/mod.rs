//! Shared test helpers: the golden fixture set and a mini JSON parser.
//!
//! The parser is deliberately small: it exists so the escaping tests can
//! read a record back and compare it with what went in, without pulling in
//! a JSON library (the crate has zero dependencies, and so do its tests).

#![allow(dead_code)]

use verdict_weight::sha256::sha256;
use verdict_weight::{Coverage, Outcome, WeightRun, WhyNoVerdict};

/// A deterministic 32-byte digest derived from a tag byte.
pub fn digest_of(tag: u8) -> [u8; 32] {
    sha256(&[tag])
}

/// Build a run from simple tuples.
#[allow(clippy::too_many_arguments)]
pub fn run(
    session_tag: u8,
    head_tag: u8,
    actors: Vec<u32>,
    regions: Vec<(u64, u64, u8, u8)>,
    coverage: (u64, u64),
    outcome: Outcome,
    started_ms: u64,
    ended_ms: u64,
) -> WeightRun {
    WeightRun {
        session_id: digest_of(session_tag),
        journal_head: digest_of(head_tag),
        actors,
        changed_regions: regions
            .into_iter()
            .map(|(offset, len, old, new)| (offset, len, digest_of(old), digest_of(new)))
            .collect(),
        coverage: Coverage {
            checked: coverage.0,
            total: coverage.1,
        },
        outcome,
        started_ms,
        ended_ms,
    }
}

/// The golden fixture set: ten runs covering the documented edges.
///
/// 1. accepted, single actor
/// 2. rejected with two reason codes
/// 3. no verdict: coverage too small
/// 4. no verdict: evidence missing (no journal attached)
/// 5. no verdict: unsupported construct
/// 6. no verdict: resource limit
/// 7. no verdict: operator abort
/// 8. empty coverage edge (zero regions, zero coverage)
/// 9. multiple actors, many regions
/// 10. many regions (256) for digest stability
pub fn golden_runs() -> Vec<WeightRun> {
    let t0 = 1_700_000_000_000;
    let mut runs = Vec::new();

    runs.push(run(
        b'S',
        b'H',
        vec![7],
        vec![(0, 4096, 1, 2)],
        (4096, 8192),
        Outcome::Accepted,
        t0,
        t0 + 1_500,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![3, 4],
        vec![(0, 1024, 3, 4), (1024, 1024, 5, 6)],
        (2048, 8192),
        Outcome::Rejected(vec![1, 3]),
        t0,
        t0 + 2_000,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![9],
        vec![(0, 64, 7, 8)],
        (64, 1_048_576),
        Outcome::NoVerdict(WhyNoVerdict::CoverageTooSmall),
        t0,
        t0 + 3_000,
    ));

    // No journal attached: the journal head stays all zeros.
    let mut no_evidence = run(
        b'S',
        b'H',
        vec![9],
        vec![(0, 64, 7, 8)],
        (64, 64),
        Outcome::NoVerdict(WhyNoVerdict::EvidenceMissing),
        t0,
        t0 + 4_000,
    );
    no_evidence.journal_head = [0u8; 32];
    runs.push(no_evidence);

    runs.push(run(
        b'S',
        b'H',
        vec![5],
        vec![(0, 128, 11, 12)],
        (128, 128),
        Outcome::NoVerdict(WhyNoVerdict::UnsupportedConstruct),
        t0,
        t0 + 5_000,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![5],
        vec![(0, 128, 13, 14)],
        (128, 4096),
        Outcome::NoVerdict(WhyNoVerdict::ResourceLimit),
        t0,
        t0 + 6_000,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![5],
        vec![(0, 128, 15, 16)],
        (128, 4096),
        Outcome::NoVerdict(WhyNoVerdict::OperatorAbort),
        t0,
        t0 + 7_000,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![1],
        Vec::new(),
        (0, 0),
        Outcome::Accepted,
        t0,
        t0 + 8_000,
    ));

    runs.push(run(
        b'S',
        b'H',
        vec![1, 2, 3, 4],
        vec![
            (0, 1024, 21, 22),
            (1024, 1024, 23, 24),
            (2048, 1024, 25, 26),
            (3072, 1024, 27, 28),
            (4096, 1024, 29, 30),
            (5120, 1024, 31, 32),
        ],
        (6144, 8192),
        Outcome::Accepted,
        t0,
        t0 + 9_000,
    ));

    let many: Vec<(u64, u64, u8, u8)> = (0..256)
        .map(|i| (i * 4096, 4096, 40 + (i % 7) as u8, 60 + (i % 5) as u8))
        .collect();
    runs.push(run(
        b'S',
        b'H',
        vec![11, 12],
        many,
        (1_048_576, 1_048_576),
        Outcome::Accepted,
        t0,
        t0 + 10_000,
    ));

    runs
}

// ---------------------------------------------------------------------------
// Mini JSON parser
// ---------------------------------------------------------------------------

/// A parsed JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum J {
    /// null
    Null,
    /// true / false
    Bool(bool),
    /// A number, kept as its source text.
    Num(String),
    /// A string.
    Str(String),
    /// An array.
    Arr(Vec<J>),
    /// An object, in document order.
    Obj(Vec<(String, J)>),
}

impl J {
    /// Look up an object member.
    pub fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The string value, if this is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// The object fields, if this is an object.
    pub fn as_obj(&self) -> Option<&[(String, J)]> {
        match self {
            J::Obj(fields) => Some(fields.as_slice()),
            _ => None,
        }
    }

    /// The array items, if this is an array.
    pub fn as_arr(&self) -> Option<&[J]> {
        match self {
            J::Arr(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// The number's source text, if this is a number.
    pub fn as_num(&self) -> Option<&str> {
        match self {
            J::Num(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Parse a JSON document.
pub fn parse(text: &str) -> Result<J, String> {
    let mut p = P {
        b: text.as_bytes(),
        i: 0,
    };
    p.ws();
    let value = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err("trailing bytes after document".to_string());
    }
    Ok(value)
}

const QUOTE: u8 = 0x22;
const BACKSLASH: u8 = 0x5c;
const LBRACE: u8 = 0x7b;
const RBRACE: u8 = 0x7d;
const LBRACKET: u8 = 0x5b;
const RBRACKET: u8 = 0x5d;
const COLON: u8 = 0x3a;
const COMMA: u8 = 0x2c;
const MINUS: u8 = 0x2d;

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if c == 0x20 || c == 0x09 || c == 0x0a || c == 0x0d {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn value(&mut self) -> Result<J, String> {
        if self.i >= self.b.len() {
            return Err("unexpected end of document".to_string());
        }
        match self.b[self.i] {
            LBRACE => self.object(),
            LBRACKET => self.array(),
            QUOTE => self.string(),
            0x74 => self.literal("true", J::Bool(true)),
            0x66 => self.literal("false", J::Bool(false)),
            0x6e => self.literal("null", J::Null),
            _ => self.number(),
        }
    }

    fn literal(&mut self, text: &str, value: J) -> Result<J, String> {
        let bytes = text.as_bytes();
        if self.b.len() < self.i + bytes.len() || &self.b[self.i..self.i + bytes.len()] != bytes {
            return Err("bad literal".to_string());
        }
        self.i += bytes.len();
        Ok(value)
    }

    fn number(&mut self) -> Result<J, String> {
        let start = self.i;
        if self.i < self.b.len() && self.b[self.i] == MINUS {
            self.i += 1;
        }
        while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
            self.i += 1;
        }
        if start == self.i {
            return Err("bad number".to_string());
        }
        Ok(J::Num(
            String::from_utf8_lossy(&self.b[start..self.i]).into_owned(),
        ))
    }

    fn string(&mut self) -> Result<J, String> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.i >= self.b.len() {
                return Err("unterminated string".to_string());
            }
            let c = self.b[self.i];
            if c == QUOTE {
                self.i += 1;
                break;
            }
            if c == BACKSLASH {
                self.i += 1;
                if self.i >= self.b.len() {
                    return Err("unterminated escape".to_string());
                }
                let e = self.b[self.i];
                self.i += 1;
                match e {
                    0x22 => out.push(0x22),
                    0x5c => out.push(0x5c),
                    0x2f => out.push(0x2f),
                    0x62 => out.push(0x08),
                    0x66 => out.push(0x0c),
                    0x6e => out.push(0x0a),
                    0x72 => out.push(0x0d),
                    0x74 => out.push(0x09),
                    0x75 => {
                        let cp = self.hex4()?;
                        if (0xd800..0xdc00).contains(&cp) {
                            if self.i + 1 < self.b.len()
                                && self.b[self.i] == BACKSLASH
                                && self.b[self.i + 1] == 0x75
                            {
                                self.i += 2;
                                let low = self.hex4()?;
                                if !(0xdc00..0xe000).contains(&low) {
                                    return Err("bad low surrogate".to_string());
                                }
                                let combined = 0x10000 + ((cp - 0xd800) << 10) + (low - 0xdc00);
                                push_code_point(&mut out, combined);
                            } else {
                                return Err("lone high surrogate".to_string());
                            }
                        } else {
                            push_code_point(&mut out, cp);
                        }
                    }
                    _ => return Err("unknown escape".to_string()),
                }
            } else {
                out.push(c);
                self.i += 1;
            }
        }
        String::from_utf8(out)
            .map(J::Str)
            .map_err(|e| format!("invalid utf-8 in string: {e}"))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        if self.i + 4 > self.b.len() {
            return Err("short unicode escape".to_string());
        }
        let mut value: u32 = 0;
        for k in 0..4 {
            let c = self.b[self.i + k];
            let digit = match c {
                0x30..=0x39 => u32::from(c - 0x30),
                0x61..=0x66 => u32::from(c - 0x61) + 10,
                0x41..=0x46 => u32::from(c - 0x41) + 10,
                _ => return Err("bad hex digit".to_string()),
            };
            value = value * 16 + digit;
        }
        self.i += 4;
        Ok(value)
    }

    fn object(&mut self) -> Result<J, String> {
        self.i += 1;
        let mut fields: Vec<(String, J)> = Vec::new();
        self.ws();
        if self.i < self.b.len() && self.b[self.i] == RBRACE {
            self.i += 1;
            return Ok(J::Obj(fields));
        }
        loop {
            self.ws();
            let key = match self.string()? {
                J::Str(s) => s,
                _ => return Err("object key is not a string".to_string()),
            };
            self.ws();
            if self.i >= self.b.len() || self.b[self.i] != COLON {
                return Err("missing colon".to_string());
            }
            self.i += 1;
            self.ws();
            let value = self.value()?;
            fields.push((key, value));
            self.ws();
            if self.i >= self.b.len() {
                return Err("unterminated object".to_string());
            }
            match self.b[self.i] {
                COMMA => self.i += 1,
                RBRACE => {
                    self.i += 1;
                    break;
                }
                _ => return Err("expected comma or brace".to_string()),
            }
        }
        Ok(J::Obj(fields))
    }

    fn array(&mut self) -> Result<J, String> {
        self.i += 1;
        let mut items: Vec<J> = Vec::new();
        self.ws();
        if self.i < self.b.len() && self.b[self.i] == RBRACKET {
            self.i += 1;
            return Ok(J::Arr(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            if self.i >= self.b.len() {
                return Err("unterminated array".to_string());
            }
            match self.b[self.i] {
                COMMA => self.i += 1,
                RBRACKET => {
                    self.i += 1;
                    break;
                }
                _ => return Err("expected comma or bracket".to_string()),
            }
        }
        Ok(J::Arr(items))
    }
}

fn push_code_point(out: &mut Vec<u8>, cp: u32) {
    if cp < 0x80 {
        out.push(cp as u8);
    } else if cp < 0x800 {
        out.push(0xc0 | (cp >> 6) as u8);
        out.push(0x80 | (cp & 0x3f) as u8);
    } else if cp < 0x10000 {
        out.push(0xe0 | (cp >> 12) as u8);
        out.push(0x80 | ((cp >> 6) & 0x3f) as u8);
        out.push(0x80 | (cp & 0x3f) as u8);
    } else {
        out.push(0xf0 | (cp >> 18) as u8);
        out.push(0x80 | ((cp >> 12) & 0x3f) as u8);
        out.push(0x80 | ((cp >> 6) & 0x3f) as u8);
        out.push(0x80 | (cp & 0x3f) as u8);
    }
}
