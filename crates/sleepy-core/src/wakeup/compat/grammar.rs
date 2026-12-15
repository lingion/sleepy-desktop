//! WakeUp 兼容解析链共享字符/正则工具。
//! 对位 sleepy-jw/src/script/grammar.rs(b356e2349 JwScriptSource.kt 字符表)的精简子集。
//! JDK17 真值表拷贝自 jw-0 的冻结 oracle 扫描(fixtures/jdk17_unicode_scans.json,
//! sha256 8fbef8a7…),保证 Char.isWhitespace/isDigit/isLetter 与标识符分类与 JVM 一致。
//! 引擎差异(逐字对源, 不静默近似): Java \s \d \w 默认 ASCII, fancy-regex 为 Unicode,
//! 编译前经 java_s 展开; Java $ 无 MULTILINE 时也匹配末尾终止符前, find_java_dollar 仿真。

use std::sync::OnceLock;

use fancy_regex::Regex;

pub const JS_IDENTIFIER_START: &str = r"[\p{L}\p{Nl}_$]";
pub const JS_IDENTIFIER_PART: &str = r"[\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]";

pub fn js_identifier() -> String {
    format!("{JS_IDENTIFIER_START}{JS_IDENTIFIER_PART}*")
}

pub fn js_identifier_path() -> String {
    let id = js_identifier();
    format!("{id}(?:\\s*\\.\\s*{id})*")
}

pub fn part_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(JS_IDENTIFIER_PART).expect("identifier part pattern"))
}

/// Java `\s` `\d` `\w` → 显式 ASCII 展开(常量保持与 Kotlin 逐字一致, 仅编译时改写)。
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

/// 编译 Kotlin Regex 字面量(不做锚定)。
pub fn regex(pattern: &str) -> Regex {
    Regex::new(&java_s(pattern)).expect("baseline regex compiles")
}

/// Kotlin Regex.matchEntire 对位(双向锚定)。
pub fn match_entire(pattern: &str) -> Regex {
    Regex::new(&format!(r"\A(?:{})\z", java_s(pattern))).expect("baseline regex compiles")
}

/// Java `$` 无 MULTILINE 时匹配输入末尾或末尾行终止符前(\n, \r\n, \r, \u0085,  ,  )。
pub fn find_java_dollar<'t>(re: &Regex, text: &'t str) -> Option<fancy_regex::Match<'t>> {
    if let Ok(Some(m)) = re.find(text) {
        return Some(m);
    }
    for term in ["\r\n", "\n", "\r", "\u{0085}", "\u{2028}", "\u{2029}"] {
        if let Some(stripped) = text.strip_suffix(term) {
            if let Ok(Some(m)) = re.find(stripped) {
                return Some(m);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// JDK17 真值字符表(冻结 oracle 扫描)。
// ---------------------------------------------------------------------------

pub(crate) struct Scans {
    pub whitespace: Vec<(u32, u32)>,
    pub digit: Vec<(u32, u32)>,
    pub letter: Vec<(u32, u32)>,
    pub letter_or_digit: Vec<(u32, u32)>,
    pub id_start: Vec<(u32, u32)>,
    pub id_part: Vec<(u32, u32)>,
    pub digit10: Vec<(u32, u32)>,
}

pub(crate) fn scans() -> &'static Scans {
    static SCANS: OnceLock<Scans> = OnceLock::new();
    SCANS.get_or_init(|| {
        let raw = include_str!("fixtures/jdk17_unicode_scans.json");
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

/// Kotlin Char.isWhitespace() = Character.isWhitespace(c) || isSpaceChar(c)(JDK17 表)。
pub fn char_is_kotlin_whitespace(c: u16) -> bool {
    in_ranges(&scans().whitespace, c as u32)
}

pub fn char_is_java_digit(c: u16) -> bool {
    in_ranges(&scans().digit, c as u32)
}

pub fn char_is_java_letter_or_digit(c: u16) -> bool {
    in_ranges(&scans().letter_or_digit, c as u32)
}

pub fn id_start_u16(c: u16) -> bool {
    in_ranges(&scans().id_start, c as u32)
}

pub fn id_part_u16(c: u16) -> bool {
    in_ranges(&scans().id_part, c as u32)
}

/// Java String.trim(): 剥首尾 <= U+0020 字符。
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

/// Kotlin String.trim()。
pub fn kotlin_trim(s: &str) -> &str {
    s.trim_matches(kotlin_whitespace_char)
}

pub fn kotlin_trim_start(s: &str) -> &str {
    s.trim_start_matches(kotlin_whitespace_char)
}

pub fn kotlin_whitespace_char(c: char) -> bool {
    let u = c as u32;
    u <= 0xFFFF && char_is_kotlin_whitespace(u as u16)
}

/// Kotlin Regex("\\s+").replace(s, ""): Java \s = [ \t\n\x0B\f\r] 仅 ASCII。
pub fn collapse_java_s(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"[ \t\n\x0B\f\r]+").expect("java \\s"));
    re.replace_all(s, "").into_owned()
}

/// Kotlin String.toIntOrNull() = Integer.parseInt(s, 10): 可选 +/- 后逐 UTF-16 字符
/// Character.digit(c, 10)(Unicode Nd 数字接受, 非 BMP 码点拒绝), i32 溢出拒绝。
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

fn digit10(c: u16) -> Option<u32> {
    let table = &scans().digit10;
    table
        .binary_search_by(|&(cp, _)| cp.cmp(&(c as u32)))
        .ok()
        .map(|i| table[i].1)
}

/// Kotlin String.toLongOrNull(): 同 toIntOrNull 的 Character.digit 接受面, i64 溢出界。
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

/// Kotlin Regex.escape — 非字母数字 ASCII 一律加反斜杠。
pub fn regex_escape(literal: &str) -> String {
    let mut out = String::new();
    for c in literal.chars() {
        if !c.is_ascii_alphanumeric() && c != '_' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
