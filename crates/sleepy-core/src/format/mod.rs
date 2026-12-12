//! sleepy-v1 原生格式三件套(纯函数层 / 行式解析 / 导出), 对位安卓 data/parser/。
//! 证据基线: b356e2349 SleepyNativeFormat.kt / SleepyNativeParser.kt / SleepyNativeExporter.kt。

pub mod native;
pub mod native_exporter;
pub mod native_parser;
pub mod order_contract;
pub mod schedule_exporter;
pub mod schedule_parser;

use std::collections::BTreeSet;

use chrono::{Datelike, Duration, Local, NaiveDate};

/// Kotlin String.toIntOrNull 语义: 可选 +/- 前缀 + 纯 ASCII 数字, 溢出返回 None, 不 trim。
/// 收敛点: core-1 deferred minor(time_table.rs 与 model.rs 两处私有重复)的单一实现,
/// format 家族全部走这里; 既有两处由终审 triage 决定是否切换(本批禁碰)。
pub(crate) fn kotlin_to_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

/// Kotlin String.toLongOrNull 语义, 同 [kotlin_to_int]。解析器单元消费(P 头 id 列)。
#[allow(dead_code)]
pub(crate) fn kotlin_to_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok()
}

/// Kotlin Char.isWhitespace = java.lang.Character.isWhitespace ∪ isSpaceChar:
/// (ASCII 0x09..0x0D / 0x1C..0x20) ∪ Unicode 空格分隔符 Zs(含 NBSP U+00A0, 不含 U+2007/U+202F)
/// ∪ U+2028/U+2029。注意 NEL U+0085 不在其中(Java isWhitespace 排除), Rust char::is_whitespace 含它。
pub(crate) fn kotlin_char_is_whitespace(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1C}'..='\u{20}')
        || (c.is_whitespace() && !matches!(c, '\u{0085}' | '\u{2007}' | '\u{202F}'))
}

/// Kotlin String.trim(): 剥去首尾 Char.isWhitespace(见上, Unicode 口径, 含全角空格/NBSP)。
/// Java String.trim 的 <=U+0020 口径不是这里的语义。
pub(crate) fn kotlin_trim(s: &str) -> &str {
    s.trim_matches(kotlin_char_is_whitespace)
}

/// Kotlin String.isBlank(): 空串或全部字符 Char.isWhitespace。
pub(crate) fn kotlin_is_blank(s: &str) -> bool {
    s.chars().all(kotlin_char_is_whitespace)
}

/// Java String.lines() 语义: 按 \n / \r\n / \r 切行, 终止符不算行内容,
/// 末尾终止符后不产生空行("a\n" → ["a"], "" → [])。
pub(crate) fn java_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                i += 1;
                start = i;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                i += 1;
                if i < bytes.len() && bytes[i] == b'\n' {
                    i += 1;
                }
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// LocalDate.now(AppClock).with(DayOfWeek.MONDAY)(SleepyNativeParser.kt:312-313):
/// 业务时区 Asia/Shanghai 的今天归到「所在 ISO 周」的周一, 周日归上周一。解析器单元消费。
#[allow(dead_code)]
pub(crate) fn today_monday() -> NaiveDate {
    let today = Local::now()
        .with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap())
        .date_naive();
    monday_of(today)
}

/// LocalDate.with(DayOfWeek.MONDAY) 语义(ISO 周): date - weekday.num_days_from_monday()。
pub(crate) fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// Kotlin sortedSetOf<Int>: 升序去重集合的 Rust 对位。
pub(crate) type IntSet = BTreeSet<i32>;
