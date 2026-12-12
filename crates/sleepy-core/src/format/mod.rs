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

/// Kotlin Char.isWhitespace = java.lang.Character.isWhitespace ∪ isSpaceChar。
/// isSpaceChar 对全部 Zs/Zl/Zp 为 true(含 NBSP U+00A0、FIGURE SPACE U+2007、NARROW NBSP U+202F);
/// isWhitespace 覆盖 0x09..0x0D/0x1C..0x20 与 Zs/Zl/Zp 但排除非断行空格 A0/2007/202F, 不含 NEL U+0085。
/// 并集 = {09..0D, 1C..20} ∪ 全部 Zs/Zl/Zp。实现 = 显式 09..0D/1C..20/2007
/// + Rust White_Space(含 A0/202F/2028/2029, 不含 2007, 含 0085)去 0085。
/// 全 Unicode 码点已对 JDK 两函数语义逐点核验零分歧(shell-2 Fix round 2)。
/// theme 域 course_color.rs/custom.rs 两副本同判定式, 变更须三处同步。
pub(crate) fn kotlin_char_is_whitespace(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1C}'..='\u{20}' | '\u{2007}')
        || (c.is_whitespace() && c != '\u{0085}')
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

#[cfg(test)]
mod whitespace_tests {
    use super::{kotlin_char_is_whitespace, kotlin_is_blank, kotlin_trim};

    #[test]
    fn figure_space_and_narrow_nbsp_are_whitespace() {
        // JDK Character.isSpaceChar 对全部 Zs 为 true(含 U+2007/U+202F),
        // isWhitespace 虽排除二者, Kotlin Char.isWhitespace 取并集仍 true。
        assert!(kotlin_char_is_whitespace('\u{2007}'), "FIGURE SPACE 应为空白");
        assert!(kotlin_char_is_whitespace('\u{202F}'), "NARROW NBSP 应为空白");
        assert!(kotlin_is_blank("\u{2007}"));
        assert!(kotlin_is_blank("\u{202F}"));
        assert_eq!(kotlin_trim("\u{202F}x\u{2007}"), "x");
    }

    #[test]
    fn jdk_edge_chars_1c_1f_true_nel_false_nbsp_true() {
        for c in ['\u{1C}', '\u{1D}', '\u{1E}', '\u{1F}'] {
            assert!(kotlin_char_is_whitespace(c), "U+{:04X} 应为空白", c as u32);
        }
        assert!(!kotlin_char_is_whitespace('\u{0085}'), "NEL 非空白");
        assert!(!kotlin_is_blank("\u{0085}"));
        assert_eq!(kotlin_trim("\u{0085}x\u{0085}"), "\u{0085}x\u{0085}");
        assert!(kotlin_char_is_whitespace('\u{00A0}'), "NBSP 应为空白");
        assert!(kotlin_char_is_whitespace('\u{2028}'), "Zl 应为空白");
        assert!(kotlin_char_is_whitespace('\u{2029}'), "Zp 应为空白");
        assert!(kotlin_char_is_whitespace('\u{3000}'), "全角空格应为空白");
        assert!(!kotlin_char_is_whitespace('x'));
    }
}
