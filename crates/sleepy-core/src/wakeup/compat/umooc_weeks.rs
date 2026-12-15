//! JwUmoocWeeks.kt(b356e2349)对位 — UMOOC 周次表达式。
//! 排除段必须先按集合剔除, 再切分包含段。

use std::collections::BTreeSet;
use std::sync::OnceLock;

use fancy_regex::Regex;

use super::grammar;

pub fn umooc_weeks(raw: &str) -> Vec<i32> {
    static EXCLUSION: OnceLock<Regex> = OnceLock::new();
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    // Kotlin: Regex("""^(.*?)(?:\(除([^()]*)\)|除([^()]*))$""")
    let exclusion_re = EXCLUSION.get_or_init(|| {
        Regex::new(&grammar::java_s(r"^(.*?)(?:\(除([^()]*)\)|除([^()]*))$"))
            .expect("exclusion regex")
    });
    // Kotlin: Regex("""(?:([单双全])周?)?第?([0-9]+)(?:-([0-9]+))?([单双全])?周?(?:\(([单双全])周?\))?""")
    let token_re = TOKEN.get_or_init(|| {
        Regex::new(&format!(
            r"\A(?:{})\z",
            grammar::java_s(
                r"(?:([单双全])周?)?第?([0-9]+)(?:-([0-9]+))?([单双全])?周?(?:\(([单双全])周?\))?"
            )
        ))
        .expect("umooc token regex")
    });

    let text = grammar::collapse_java_s(
        &grammar::kotlin_trim(raw)
            .replace('（', "(")
            .replace('）', ")"),
    );
    let caps = exclusion_re.captures(&text).ok().flatten();
    let (include, exclude) = match &caps {
        Some(c) => {
            let g = |i: usize| c.get(i).map(|m| m.as_str()).unwrap_or("");
            let ex = if g(2).is_empty() {
                g(3).to_string()
            } else {
                g(2).to_string()
            };
            (g(1).to_string(), Some(ex))
        }
        None => (text.clone(), None),
    };

    fn week_set(
        expression: &str,
        allow_source_default: bool,
        token_re: &Regex,
    ) -> Option<BTreeSet<i32>> {
        // DEX o0O 0x46a..0x524 只对这三个显式标签声明 18。
        // 缺失/未知周次文本永不获得该默认。
        if allow_source_default && matches!(expression, "全周" | "单周" | "双周") {
            return Some(
                (1..=18)
                    .filter(|w| {
                        expression == "全周" || w % 2 == if expression == "单周" { 1 } else { 0 }
                    })
                    .collect(),
            );
        }
        let mut weeks: BTreeSet<i32> = BTreeSet::new();
        for token in expression.split([',', '，', '、', '.']) {
            let caps = token_re.captures(token).ok().flatten()?;
            let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
            let first = grammar::java_parse_int(g(2))?;
            let last_text = if g(3).is_empty() { g(2) } else { g(3) };
            let last = grammar::java_parse_int(last_text)?;
            if !(1..=366).contains(&first) || !(first..=366).contains(&last) {
                return None;
            }
            let mut markers: Vec<&str> = Vec::new();
            for m in [g(1), g(4), g(5)] {
                if !m.is_empty() && !markers.contains(&m) {
                    markers.push(m);
                }
            }
            if markers.len() > 1 {
                return None;
            }
            let parity = match markers.first().copied() {
                Some("单") => 1,
                Some("双") => 2,
                _ => 0,
            };
            for w in first..=last {
                if parity == 0 || w % 2 == parity % 2 {
                    weeks.insert(w);
                }
            }
        }
        Some(weeks)
    }

    let Some(included) = week_set(&include, true, token_re) else {
        return Vec::new();
    };
    let excluded = match exclude {
        None => BTreeSet::new(),
        Some(ex) => match week_set(&ex, false, token_re) {
            Some(set) => set,
            None => return Vec::new(),
        },
    };
    included.difference(&excluded).copied().collect()
}
