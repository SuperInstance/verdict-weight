//! A minimal JSON value and writer.
//!
//! Hand-rolled on purpose: the crate has zero dependencies, and a verdict
//! record is a fixed shape that does not need a general-purpose serializer.
//! The writer follows the published `verdict-log` writer byte for byte, so
//! a record emitted here is byte-comparable with one emitted by the
//! reference crate:
//!
//! - `"` is written as `\"` and `\` as `\\`;
//! - `\u{08}`, `\u{0c}`, `\n`, `\r` and `\t` use their short escapes;
//! - every other character below `U+0020` becomes `\u00xx` with lowercase
//!   hexadecimal digits;
//! - every other character, including all non-ASCII text, is passed through
//!   as UTF-8.
//!
//! Object key order is the order the fields were added: there is no sorting
//! and no map, so the output is a pure function of the input.

use alloc::string::String;
use alloc::vec::Vec;

/// A JSON value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` / `false`.
    Bool(bool),
    /// An unsigned integer.
    UInt(u64),
    /// A signed integer.
    Int(i64),
    /// A string.
    Str(String),
    /// An array.
    Array(Vec<Json>),
    /// An object; the field order is the canonical order.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Build an object from borrowed keys, preserving the given order.
    pub fn obj(fields: Vec<(&str, Json)>) -> Json {
        Json::Object(
            fields
                .into_iter()
                .map(|(k, v)| (String::from(k), v))
                .collect(),
        )
    }

    /// Build a string value.
    pub fn string(value: impl Into<String>) -> Json {
        Json::Str(value.into())
    }

    /// Compact JSON text (no spaces, no newlines).
    pub fn to_compact(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    /// Write the compact JSON text into `out`.
    pub fn write_compact(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::UInt(v) => push_u64(out, *v),
            Json::Int(v) => push_i64(out, *v),
            Json::Str(v) => write_escaped(v, out),
            Json::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_compact(out);
                }
                out.push(']');
            }
            Json::Object(fields) => {
                out.push('{');
                for (i, (key, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped(key, out);
                    out.push(':');
                    value.write_compact(out);
                }
                out.push('}');
            }
        }
    }
}

/// Write a JSON string literal, escaping exactly the characters the published
/// writer escapes.
pub fn write_escaped(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u");
                let code = c as u32;
                const HEX: [u8; 16] = *b"0123456789abcdef";
                out.push(HEX[((code >> 12) & 0xf) as usize] as char);
                out.push(HEX[((code >> 8) & 0xf) as usize] as char);
                out.push(HEX[((code >> 4) & 0xf) as usize] as char);
                out.push(HEX[(code & 0xf) as usize] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_u64(out: &mut String, mut v: u64) {
    if v == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    for b in &buf[i..] {
        out.push(*b as char);
    }
}

fn push_i64(out: &mut String, v: i64) {
    if v < 0 {
        out.push('-');
        // -(i64::MIN) overflows; cast through u64.
        push_u64(out, (v as i128).unsigned_abs() as u64);
    } else {
        push_u64(out, v as u64);
    }
}
