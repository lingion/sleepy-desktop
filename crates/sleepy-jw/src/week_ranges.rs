//! Explicit week lists for declared school layouts; unknown text invalidates
//! the whole arrangement. Kotlin parity: JwSchoolWeekRanges.kt (b356e2349).
//! The two regex literals below are the Kotlin raw strings character for character.

use std::sync::OnceLock;

use fancy_regex::Regex;

use crate::script::grammar;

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
                // m.start() is a byte offset into text; suffix is at the end.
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
        // Resource bound, not a claim about a school's semester length.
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
    // Kotlin result.distinct(): global order-preserving dedup. Vec::dedup only
    // removes adjacent duplicates ("1-5,8,1-5" would keep both 1-5 triples).
    let mut seen = std::collections::HashSet::new();
    result.retain(|triple| seen.insert(*triple));
    result
}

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
        if let Some(&(prev_first, prev_last)) = result.last() {
            if first as i64 <= prev_last as i64 + 1 {
                let merged = (prev_first, prev_last.max(last));
                let idx = result.len() - 1;
                result[idx] = merged;
                continue;
            }
        }
        result.push((first, last));
    }
    result
}
