//! sleepy-v1 原生格式三件套(纯函数层 / 行式解析 / 导出), 对位安卓 data/parser/。
//! 证据基线: b356e2349 SleepyNativeFormat.kt / SleepyNativeParser.kt / SleepyNativeExporter.kt。

pub mod kotlinx_json;
pub mod native;
pub mod native_exporter;
pub mod native_parser;
pub mod order_contract;
pub mod schedule_exporter;
pub mod schedule_parser;

use std::collections::BTreeSet;

use chrono::{Datelike, Duration, Local, NaiveDate};

/// Kotlin String.toIntOrNull = Integer.parseInt(s, 10): 可选 ASCII +/- 前缀后
/// 逐 UTF-16 字符 Character.digit(c, 10)(BMP 内 Unicode Nd 数字接受, 含全角/阿拉伯-印度/
/// 天城体; 增补平面代理对拒绝), i32 溢出拒绝, 不 trim。
/// 单点真源 = wakeup::compat::grammar 的冻结 JDK17 oracle 表(core-5 增补 1 修正
/// 旧 is_ascii_digit 判定); format 侧为公共薄转发面。
pub fn kotlin_to_int(s: &str) -> Option<i32> {
    crate::wakeup::compat::grammar::java_parse_int(s)
}

/// Kotlin String.toLongOrNull 语义, 同 [kotlin_to_int] 的 Character.digit 接受面, i64 溢出界。
pub fn kotlin_to_long(s: &str) -> Option<i64> {
    crate::wakeup::compat::grammar::java_parse_long(s)
}

/// Kotlin Char.isWhitespace = java.lang.Character.isWhitespace ∪ isSpaceChar。
/// isSpaceChar 对全部 Zs/Zl/Zp 为 true(含 NBSP U+00A0、FIGURE SPACE U+2007、NARROW NBSP U+202F);
/// isWhitespace 覆盖 0x09..0x0D/0x1C..0x20 与 Zs/Zl/Zp 但排除非断行空格 A0/2007/202F, 不含 NEL U+0085。
/// 并集 = {09..0D, 1C..20} ∪ 全部 Zs/Zl/Zp。实现 = 显式 09..0D/1C..20/2007
/// + Rust White_Space(含 A0/202F/2028/2029, 不含 2007, 含 0085)去 0085。
///   全 Unicode 码点已对 JDK 两函数语义逐点核验零分歧(shell-2 Fix round 2)。
///   core-5 收敛: 判定真源统一为 wakeup::compat::grammar 的冻结 JDK17 oracle 表,
///   本函数与 trim/blank 为公共薄转发面(app theme/agenda 与 jw 谓词区消费)。
pub fn kotlin_char_is_whitespace(c: char) -> bool {
    crate::wakeup::compat::grammar::kotlin_whitespace_char(c)
}

/// Kotlin String.trim(): 剥去首尾 Char.isWhitespace(见上, Unicode 口径, 含全角空格/NBSP)。
/// Java String.trim 的 <=U+0020 口径不是这里的语义。
pub fn kotlin_trim(s: &str) -> &str {
    crate::wakeup::compat::grammar::kotlin_trim(s)
}

/// Kotlin String.isBlank(): 空串或全部字符 Char.isWhitespace。
pub fn kotlin_is_blank(s: &str) -> bool {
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
        assert!(
            kotlin_char_is_whitespace('\u{2007}'),
            "FIGURE SPACE 应为空白"
        );
        assert!(
            kotlin_char_is_whitespace('\u{202F}'),
            "NARROW NBSP 应为空白"
        );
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
