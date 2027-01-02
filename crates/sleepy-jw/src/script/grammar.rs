//! Unicode JS identifier grammar. Kotlin parity: JwScriptSource.kt:6-13 (b356e2349).
//!
//! The pattern constants below are the Kotlin raw strings CHARACTER FOR
//! CHARACTER (SOP iron rule: no from-memory regex rewrites). `\u200C`/`\u200D`
//! stay as escape text — Kotlin's raw string keeps them literal and
//! java.util.regex interprets them; fancy-regex accepts the same `\uXXXX`
//! escape, so the constants are byte-identical across both languages.
//!
//! Engine differences (annotated, never silently approximated):
//! 1. Kotlin `\p{L}` etc. resolve against the JDK's Unicode table (Android ART /
//!    temurin-17 = Unicode 13.0), while fancy-regex delegates to regex-syntax
//!    (Unicode 16). Codepoints assigned between the two versions classify
//!    differently. The mask lexer therefore uses the JDK17 ground-truth tables
//!    embedded from the frozen oracle scan (tests/fixtures/jdk17_unicode_scans.json),
//!    and `engine_divergence` tests pin the exact divergence set so the difference
//!    is visible instead of silent.
//! 2. Java `\s` is ASCII-only ([ \t\n\x0B\f\r]); fancy-regex `\s` is Unicode.
//!    Compiled patterns go through `java_s` which rewrites `\s` to `(?-u:\s)`
//!    outside character classes — a documented engine shim, constants stay verbatim.
//! 3. Java `$` (no MULTILINE) also matches before a final line terminator;
//!    Rust `$` matches only at haystack end. `find_java_dollar` emulates the
//!    Java success set for end-anchored patterns.

use std::sync::OnceLock;

use fancy_regex::Regex;

pub const JS_IDENTIFIER_START: &str = r"[\p{L}\p{Nl}_$]";
pub const JS_IDENTIFIER_PART: &str = r"[\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]";

/// Kotlin: "$JS_IDENTIFIER_START$JS_IDENTIFIER_PART*" — interpolation expanded verbatim.
pub fn js_identifier() -> String {
    format!("{JS_IDENTIFIER_START}{JS_IDENTIFIER_PART}*")
}

/// Kotlin: "$JS_IDENTIFIER(?:\s*\.\s*$JS_IDENTIFIER)*"
pub fn js_identifier_path() -> String {
    let id = js_identifier();
    format!("{id}(?:\\s*\\.\\s*{id})*")
}

pub fn start_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(JS_IDENTIFIER_START).expect("identifier start pattern"))
}

pub fn part_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(JS_IDENTIFIER_PART).expect("identifier part pattern"))
}

pub fn identifier_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(&js_identifier()).expect("identifier pattern"))
}

pub fn identifier_path_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(&js_identifier_path()).expect("identifier path pattern"))
}

/// Engine shim: Java `\s` `\d` `\w` are ASCII-only by default; fancy-regex
/// makes them Unicode (and rejects `(?-u:\s)` outright). Rewrite them to their
/// explicit ASCII expansions so compiled behavior matches java.util.regex.
/// The public constants remain character-identical to Kotlin; only compilation
/// applies this shim. Uppercase negations inside classes (\S \D \W) are not
/// used by any ported pattern and pass through.
pub fn java_s(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s') if !in_class => out.push_str("[ \\t\\n\\x0B\\f\\r]"),
                Some('S') if !in_class => out.push_str("[^ \\t\\n\\x0B\\f\\r]"),
                Some('d') if !in_class => out.push_str("[0-9]"),
                Some('D') if !in_class => out.push_str("[^0-9]"),
                Some('w') if !in_class => out.push_str("[a-zA-Z0-9_]"),
                Some('W') if !in_class => out.push_str("[^a-zA-Z0-9_]"),
                Some('s') if in_class => out.push_str(" \\t\\n\\x0B\\f\\r"),
                Some('d') if in_class => out.push_str("0-9"),
                Some('w') if in_class => out.push_str("a-zA-Z0-9_"),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            if c == '[' && !in_class {
                in_class = true;
            } else if c == ']' && in_class {
                in_class = false;
            }
            out.push(c);
        }
    }
    out
}

/// Java `$` without MULTILINE matches at end of input OR before a final line
/// terminator (\n, \r\n, \r, \u0085, \u2028, \u2029). Emulate by retrying the
/// end-anchored pattern on the input minus one final terminator.
pub fn find_java_dollar<'t>(re: &Regex, text: &'t str) -> Option<fancy_regex::Match<'t>> {
    if let Ok(Some(m)) = re.find(text) {
        return Some(m);
    }
    for term in ["\r\n", "\n", "\r", "\u{0085}", "\u{2028}", "\u{2029}"] {
        if let Some(stripped) = text.strip_suffix(term) {
            if let Ok(Some(m)) = re.find(stripped) {
                // Offsets are relative to the same start; the match lies inside
                // the stripped prefix, so they are valid for `text` as well.
                return Some(m);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// JDK17 ground-truth character tables (oracle scan of Character.isWhitespace /
// isSpaceChar / isDigit / isLetter and the Kotlin regex classes; char-domain
// tables cover the BMP, regex-class tables cover all codepoints).
// ---------------------------------------------------------------------------

struct Scans {
    whitespace: Vec<(u32, u32)>,
    digit: Vec<(u32, u32)>,
    letter: Vec<(u32, u32)>,
    letter_or_digit: Vec<(u32, u32)>,
    id_start: Vec<(u32, u32)>,
    id_part: Vec<(u32, u32)>,
    digit10: Vec<(u32, u32)>,
}

fn scans() -> &'static Scans {
    static SCANS: OnceLock<Scans> = OnceLock::new();
    SCANS.get_or_init(|| {
        let raw = include_str!("../../tests/fixtures/jdk17_unicode_scans.json");
        let v: serde_json::Value = serde_json::from_str(raw).expect("jdk17 scan fixture");
        let get = |key: &str| -> Vec<(u32, u32)> {
            v[key]
                .as_array()
                .expect("scan array")
                .iter()
                .map(|r| (r[0].as_u64().unwrap() as u32, r[1].as_u64().unwrap() as u32))
                .collect()
        };
        Scans {
            whitespace: get("char_isWhitespace_or_isSpaceChar"),
            digit: get("char_isDigit"),
            letter: get("char_isLetter"),
            letter_or_digit: get("char_isLetterOrDigit"),
            id_start: get("jsIdentifierStart"),
            id_part: get("jsIdentifierPart"),
            digit10: get("char_digit10"),
        }
    })
}

fn in_ranges(ranges: &[(u32, u32)], c: u32) -> bool {
    ranges
        .binary_search_by(|&(lo, hi)| {
            if c < lo {
                std::cmp::Ordering::Greater
            } else if c > hi {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Kotlin Char.isWhitespace() = Character.isWhitespace(c) || Character.isSpaceChar(c).
/// JDK17 table; deliberately NOT Rust char::is_whitespace (NBSP/BOM differ).
pub fn char_is_kotlin_whitespace(c: u16) -> bool {
    in_ranges(&scans().whitespace, c as u32)
}

pub fn char_is_java_digit(c: u16) -> bool {
    in_ranges(&scans().digit, c as u32)
}

pub fn char_is_java_letter(c: u16) -> bool {
    in_ranges(&scans().letter, c as u32)
}

pub fn char_is_java_letter_or_digit(c: u16) -> bool {
    in_ranges(&scans().letter_or_digit, c as u32)
}

/// Identifier start per the frozen Kotlin regex on JDK17, asked per UTF-16 unit
/// (the mask lexer tests each Char alone; surrogate halves never match).
pub fn id_start_u16(c: u16) -> bool {
    in_ranges(&scans().id_start, c as u32)
}

pub fn id_part_u16(c: u16) -> bool {
    in_ranges(&scans().id_part, c as u32)
}

/// JDK17 identifier-start membership for a full codepoint (regex-domain).
pub fn id_start_cp(c: char) -> bool {
    in_ranges(&scans().id_start, c as u32)
}

/// JDK17 identifier-part membership for a full codepoint (regex-domain).
pub fn id_part_cp(c: char) -> bool {
    in_ranges(&scans().id_part, c as u32)
}

/// Codepoints where fancy-regex (Unicode 16) and the frozen Kotlin regex on
/// JDK17 (Unicode 13) disagree on identifier-part classification. Used by the
/// divergence annotation tests; the mask lexer never consults fancy-regex.
pub fn part_engine_divergence() -> Vec<char> {
    let re = part_regex();
    let mut buf = [0u8; 4];
    let mut out = Vec::new();
    for u in 0u32..=0x10FFFF {
        let Some(c) = char::from_u32(u) else { continue };
        let s = c.encode_utf8(&mut buf);
        let fancy = re.is_match(s).unwrap_or(false);
        let jdk = id_part_cp(c);
        if fancy != jdk {
            out.push(c);
        }
    }
    out
}

pub fn start_engine_divergence() -> Vec<char> {
    let re = start_regex();
    let mut buf = [0u8; 4];
    let mut out = Vec::new();
    for u in 0u32..=0x10FFFF {
        let Some(c) = char::from_u32(u) else { continue };
        let s = c.encode_utf8(&mut buf);
        let fancy = re.is_match(s).unwrap_or(false);
        let jdk = id_start_cp(c);
        if fancy != jdk {
            out.push(c);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Java character helpers used by the string/whitespace walkers.
// ---------------------------------------------------------------------------

/// Java String.trim(): strip leading/trailing chars <= U+0020. Every such char
/// is a single ASCII byte in UTF-8, so byte offsets are valid char boundaries.
pub fn java_trim(s: &str) -> &str {
    let b = s.as_bytes();
    let mut start = 0;
    let mut end = b.len();
    while start < end && b[start] <= 0x20 {
        start += 1;
    }
    while end > start && b[end - 1] <= 0x20 {
        end -= 1;
    }
    &s[start..end]
}

/// Kotlin String.trim(): strip leading/trailing Char.isWhitespace()
/// (= Character.isWhitespace || isSpaceChar). Differs from Java trim: NBSP and
/// other Unicode space chars are stripped, U+001C..U+001F are stripped too,
/// but e.g. U+200B is not whitespace and stays.
pub fn kotlin_trim(s: &str) -> &str {
    s.trim_matches(kotlin_whitespace_char)
}

/// Kotlin String.trimStart(): leading Char.isWhitespace() only.
pub fn kotlin_trim_start(s: &str) -> &str {
    s.trim_start_matches(kotlin_whitespace_char)
}

/// Java Character.isWhitespace(c) || isSpaceChar(c) on a decoded char.
/// No astral codepoint is whitespace in Java; surrogate halves are not either.
pub fn kotlin_whitespace_char(c: char) -> bool {
    let u = c as u32;
    u <= 0xFFFF && char_is_kotlin_whitespace(u as u16)
}

/// Collapse `\s+` runs the way Kotlin Regex("\\s+") does on the JVM:
/// Java \s = [ \t\n\x0B\f\r] (ASCII only, NOT Unicode whitespace).
pub fn collapse_java_s(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"[ \t\n\x0B\f\r]+").expect("java \\s"));
    re.replace_all(s, "").into_owned()
}

/// Kotlin String.toIntOrNull() = Integer.parseInt(s, 10): optional leading
/// '+'/'-', then Character.digit(c, 10) per UTF-16 char (Unicode Nd digits are
/// accepted, astral codepoints are not), i32 overflow rejects.
pub fn java_parse_int(s: &str) -> Option<i32> {
    let u: Vec<u16> = s.encode_utf16().collect();
    if u.is_empty() {
        return None;
    }
    let (negative, digits) = match u[0] {
        c if c == u16::from(b'-') => (true, &u[1..]),
        c if c == u16::from(b'+') => (false, &u[1..]),
        _ => (false, &u[..]),
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: i64 = 0;
    for &c in digits {
        let d = digit10(c)?;
        acc = acc * 10 + d as i64;
        if acc > 2_147_483_648 {
            return None;
        }
    }
    if negative {
        if acc > 2_147_483_648 {
            return None;
        }
        Some((-acc) as i32)
    } else {
        if acc > 2_147_483_647 {
            return None;
        }
        Some(acc as i32)
    }
}

/// Kotlin String.toLongOrNull() = Long.parseLong(s, 10): same Character.digit
/// acceptance as toIntOrNull, with the i64 overflow bound.
pub fn java_parse_long(s: &str) -> Option<i64> {
    let u: Vec<u16> = s.encode_utf16().collect();
    if u.is_empty() {
        return None;
    }
    let (negative, digits) = match u[0] {
        c if c == u16::from(b'-') => (true, &u[1..]),
        c if c == u16::from(b'+') => (false, &u[1..]),
        _ => (false, &u[..]),
    };
    if digits.is_empty() {
        return None;
    }
    let bound: i128 = if negative {
        9_223_372_036_854_775_808
    } else {
        9_223_372_036_854_775_807
    };
    let mut acc: i128 = 0;
    for &c in digits {
        let d = digit10(c)?;
        acc = acc * 10 + d as i128;
        if acc > bound {
            return None;
        }
    }
    Some(if negative { (-acc) as i64 } else { acc as i64 })
}

fn digit10(c: u16) -> Option<u32> {
    let table = &scans().digit10;
    table
        .binary_search_by(|&(cp, _)| cp.cmp(&(c as u32)))
        .ok()
        .map(|i| table[i].1)
}
