//! JwSchoolWeekRanges.kt(b356e2349)对位 — 声明式学校布局的显式周次列表;
//! 未知文本使整个安排失效。两个正则字面量与 Kotlin 原串逐字一致。
//! 对位 sleepy-jw/src/week_ranges.rs(jw-0 已搬副本, 本批独立持有)。

use std::sync::OnceLock;

use fancy_regex::Regex;

use super::grammar;

pub fn school_week_ranges(raw: &str, trailing_parity_applies_to_all: bool) -> Vec<(i32, i32, i32)> {
    static SUFFIX: OnceLock<Regex> = OnceLock::new();
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    // Kotlin: Regex("""(?:\(([单双])周?\)|([单双])周?)$""")
    let suffix_re = SUFFIX.get_or_init(|| {
        Regex::new(&grammar::java_s(r"(?:\(([单双])周?\)|([单双])周?)$")).expect("suffix regex")
    });
    // Kotlin: Regex("""第?([0-9]+)(?:-([0-9]+))?([单双])?周?(?:\(([单双])周?\))?""")
    let token_re = TOKEN.get_or_init(|| {
        Regex::new(&format!(
            r"\A(?:{})\z",
            grammar::java_s(r"第?([0-9]+)(?:-([0-9]+))?([单双])?周?(?:\(([单双])周?\))?")
        ))
        .expect("token regex")
    });

    let mut text: String = grammar::collapse_java_s(
        &grammar::kotlin_trim(raw)
            .replace('（', "(")
            .replace('）', ")"),
    );
    if text.is_empty() {
        return Vec::new();
    }
    let mut global_parity = String::new();
    if trailing_parity_applies_to_all
        && text.chars().filter(|c| *c == '单' || *c == '双').count() == 1
    {
        if let Some(m) = grammar::find_java_dollar(suffix_re, &text) {
            let caps = suffix_re.captures(&text[..m.end()]).ok().flatten();
            if let Some(caps) = caps {
                let g1 = caps.get(1).map(|g| g.as_str()).unwrap_or("");
                let g2 = caps.get(2).map(|g| g.as_str()).unwrap_or("");
                global_parity = if g1.is_empty() {
                    g2.to_string()
                } else {
                    g1.to_string()
                };
                text = text[..m.start()].to_string();
            }
        }
    }
    let mut result: Vec<(i32, i32, i32)> = Vec::new();
    for token in text.split([',', '，']) {
        let Some(caps) = token_re.captures(token).ok().flatten() else {
            return Vec::new();
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let Some(first) = grammar::java_parse_int(g(1)) else {
            return Vec::new();
        };
        let last_text = if g(2).is_empty() { g(1) } else { g(2) };
        let Some(last) = grammar::java_parse_int(last_text) else {
            return Vec::new();
        };
        // 资源闸, 不是学期长度断言。
        if !(1..=366).contains(&first) || !(first..=366).contains(&last) {
            return Vec::new();
        }
        let mut markers: Vec<&str> = Vec::new();
        for m in [global_parity.as_str(), g(3), g(4)] {
            if !m.is_empty() && !markers.contains(&m) {
                markers.push(m);
            }
        }
        if markers.len() > 1 {
            return Vec::new();
        }
        let parity = match markers.first().copied() {
            Some("单") => 1,
            Some("双") => 2,
            _ => 0,
        };
        result.push((first, last, parity));
    }
    // Kotlin result.distinct(): 全局保序去重(Vec::dedup 只删相邻重复)。
    let mut seen = std::collections::HashSet::new();
    result.retain(|triple| seen.insert(*triple));
    result
}

#[allow(dead_code)]
pub fn school_node_ranges(raw: &str) -> Vec<(i32, i32)> {
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    // Kotlin: Regex("""([0-9]+)(?:\s*-\s*([0-9]+))?""")
    let token_re = TOKEN.get_or_init(|| {
        Regex::new(&format!(
            r"\A(?:{})\z",
            grammar::java_s(r"([0-9]+)(?:\s*-\s*([0-9]+))?")
        ))
        .expect("node token regex")
    });
    let mut ranges: Vec<(i32, i32)> = Vec::new();
    for token in raw.split([',', '，']) {
        let Some(caps) = token_re
            .captures(grammar::kotlin_trim(token))
            .ok()
            .flatten()
        else {
            return Vec::new();
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let Some(first) = grammar::java_parse_int(g(1)) else {
            return Vec::new();
        };
        let last_text = if g(2).is_empty() { g(1) } else { g(2) };
        let Some(last) = grammar::java_parse_int(last_text) else {
            return Vec::new();
        };
        if first < 1 || last < first {
            return Vec::new();
        }
        ranges.push((first, last));
    }
    ranges.sort_by_key(|&(first, _)| first);
    let mut result: Vec<(i32, i32)> = Vec::new();
    for (first, last) in ranges {
        match result.last_mut() {
            Some(prev) if (first as i64) <= (prev.1 as i64) + 1 => {
                prev.1 = prev.1.max(last);
            }
            _ => result.push((first, last)),
        }
    }
    result
}
