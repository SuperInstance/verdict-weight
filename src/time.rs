//! RFC 3339 timestamps from milliseconds since the Unix epoch.
//!
//! The crate never reads a clock: timestamps are caller-supplied
//! milliseconds, rendered at seconds resolution (sub-second digits are
//! truncated). Truncation is documented rather than rounded, because rounding
//! would make the mapping from milliseconds to text non-monotone at the
//! boundary and the record must be a pure function of its input.

use alloc::format;
use alloc::string::String;

/// Render milliseconds since the Unix epoch as an RFC 3339 UTC timestamp.
///
/// Sub-second digits are truncated, so `1_700_000_000_999` and
/// `1_700_000_000_000` render identically.
pub fn rfc3339_from_ms(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian (year, month, day).
///
/// This is Howard Hinnant's `civil_from_days` algorithm, a public-domain
/// date conversion, re-implemented here so the crate keeps zero
/// dependencies.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_timestamps() {
        assert_eq!(rfc3339_from_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_from_ms(1_700_000_000_000), "2023-11-14T22:13:20Z");
        // Sub-second digits are truncated, not rounded.
        assert_eq!(rfc3339_from_ms(1_700_000_000_999), "2023-11-14T22:13:20Z");
        assert_eq!(rfc3339_from_ms(1_700_000_001_000), "2023-11-14T22:13:21Z");
    }
}
