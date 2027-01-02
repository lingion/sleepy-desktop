//! ECUPL script branch — Kotlin parity: JwEcuplScriptParser.kt (b356e2349).
//! CourseTable supplies the semester origin and the HHmm matrix;
//! newActivity carries a decimal week bitmap; addActivityByTime slots bind
//! day/minutes to matrix rows. All regex literals are character-identical.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use chrono::NaiveDate;
use fancy_regex::Regex;
use scraper::Html;

use crate::course::Course;
use crate::ecupl::{details, regex, regex_escape};
use crate::html;
use crate::orgjson;
use crate::script::grammar::{self, js_identifier, js_identifier_path};
use crate::script::source::{ScriptMatch, ScriptSource};

/// R5 — CourseTable 起始日 + 时间矩阵 (DOT_MATCHES_ALL; the pattern uses \s and
/// explicit classes only, so the flag changes nothing for it).
pub const RE_COURSE_TABLE: &str =
    r#"new\s+CourseTable\s*\(\s*['"]([-\d]+?)['"]\s*,\s*\[([\d\[\],\s]+)]\s*\)"#;

/// R6 — 时间矩阵 [start_HHmm, end_HHmm]
pub const RE_TIME_PAIR: &str = r"\[(\d+)\s*,\s*(\d+)]";

/// Five-argument legacy fixture marker; not a verified schedule source.
pub const RE_NEW_ACTIVITY_5: &str =
    r#"newActivity\(\s*"[^"]*"\s*,\s*"[^"]*"\s*,\s*"[^"]*"\s*,\s*"[01-]+"\s*,\s*\d+\s*\)"#;

pub const RE_NEW_ACTIVITY_8: &str = r#"newActivity\(\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"([\d-]+)"\s*,\s*(\d+)\s*\)\s*;?"#;

pub const RE_NEW_ACTIVITY: &str = RE_NEW_ACTIVITY_8;

pub fn hhmm(value: i32) -> Option<String> {
    if value < 0 || !(0..=23).contains(&(value / 100)) || !(0..=59).contains(&(value % 100)) {
        return None;
    }
    Some(format!("{:02}:{:02}", value / 100, value % 100))
}

struct Declared {
    semester: NaiveDate,
    periods: Vec<(i32, i32)>,
    script: ScriptSource,
}

/// `it.data()` is the raw script body (Jsoup DataNode), not normalized text.
fn script_data_nodes(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    html::select(&doc, "script")
        .into_iter()
        .map(|el| {
            el.children()
                .filter_map(|n| match n.value() {
                    scraper::node::Node::Text(t) => Some(t.text.to_string()),
                    _ => None,
                })
                .collect::<String>()
        })
        .collect()
}

fn declared_source(source: &str) -> Option<Declared> {
    if !grammar::kotlin_trim_start(source).starts_with('<') {
        return None;
    }
    let re = regex(RE_COURSE_TABLE);
    let script = script_data_nodes(source)
        .into_iter()
        .map(|data| ScriptSource::new(&data))
        .find(|script| !script.matches_regex(&re).is_empty())?;
    let table = script.matches_regex(&re).into_iter().next()?;
    let semester = NaiveDate::parse_from_str(table.group(1), "%Y-%m-%d").ok()?;
    // 基线 JwEcuplScriptParser.kt:49 runCatching { JSONArray("[${group}]") }.getOrNull()
    // ?: return null — 安卓 API35 JSONTokener 构造词法拒矩阵尾逗号/NaN → 整表回退
    // (G9 修复轮1: 旧 strict_array 是 JVM 词法收尾逗号, 复审实证仍产课)。
    // 基线 JwEcuplScriptParser.kt:49 runCatching { JSONArray("[${group}]") }.getOrNull()
    // ?: return null — 安卓 API35 JSONTokener 构造词法(矩阵尾逗号产生 null 占位行,
    // :52 optJSONArray(index) ?: return null 整表回退; G9 修复轮1 切 android 词法,
    // 旧 strict_array 是 JVM 词法收尾逗号丢占位行后照常产课)。
    let rows = orgjson::android_array(&format!("[{}]", table.group(2)))?;
    if rows.is_empty() {
        return None;
    }
    let mut periods = Vec::new();
    for row in rows {
        let pair = match row {
            orgjson::AndroidValue::Array(items) if items.len() == 2 => items,
            _ => return None,
        };
        let start = grammar::java_parse_int(grammar::kotlin_trim(&pair[0].java_to_string()))?;
        let end = grammar::java_parse_int(grammar::kotlin_trim(&pair[1].java_to_string()))?;
        if start >= end || hhmm(start).is_none() || hhmm(end).is_none() {
            return None;
        }
        periods.push((start, end));
    }
    Some(Declared {
        semester,
        periods,
        script,
    })
}

pub fn source_periods(source: &str) -> Vec<(i32, String, String)> {
    let Some(declared) = declared_source(source) else {
        return Vec::new();
    };
    declared
        .periods
        .iter()
        .enumerate()
        .map(|(index, &(start, end))| {
            (
                index as i32 + 1,
                hhmm(start).expect("validated"),
                hhmm(end).expect("validated"),
            )
        })
        .collect()
}

pub fn generate(source: &str) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(declared) = declared_source(source) else {
        return out;
    };
    let Declared {
        semester,
        periods,
        script,
    } = declared;
    let starts: Vec<ScriptMatch> = script.matches(r"\bnewActivity\s*\(");
    let detail_map = details(source);
    let bound_prefix = format!(
        r"{}\s*=\s*(?:{}\s*\.\s*)?",
        js_identifier_path(),
        js_identifier_path()
    );
    let bound_re = Regex::new(&format!(r"\A(?:{})\z", grammar::java_s(&bound_prefix)))
        .expect("bound prefix regex");
    let declaration_re = format!(r"(?:var|let|const)\s+({})\s*;", js_identifier());
    // Kotlin code.matches(Regex(...)) = matchEntire; anchor both ends so a
    // code containing out-of-class characters (e.g. CJK) keeps the rawName.
    let code_re = regex(r"\A(?:[A-Za-z0-9_.-]*\d[A-Za-z0-9_.-]*)\z");
    let assignments = script.assignments();
    for (i, m) in starts.iter().enumerate() {
        let start = m.range.start;
        let end = starts
            .get(i + 1)
            .map(|n| n.range.start)
            .unwrap_or(script.text_len());
        let Some((args, closing)) = script.arguments(m.range.end - 1) else {
            continue;
        };
        if args.len() != 8 {
            continue;
        }
        let Some(teacher_value) = script.string(&args[1]) else {
            continue;
        };
        let Some(name_value) = script.string(&args[3]) else {
            continue;
        };
        let Some(room_value) = script.string(&args[5]) else {
            continue;
        };
        let Some(date_value) = script.string(&args[6]) else {
            continue;
        };
        let bound = assignments
            .iter()
            .rev()
            .find(|a| {
                a.start < start
                    && bound_re
                        .is_match(&script.text_slice(a.start..start))
                        .unwrap_or(false)
            })
            .map(|a| a.target.clone())
            .or_else(|| {
                script
                    .matches(&declaration_re)
                    .into_iter()
                    .rev()
                    .find(|d| d.range.start < start)
                    .map(|d| d.group(1).to_string())
            });
        let Some(bound) = bound else { continue };
        let slot = regex(&format!(
            r"\baddActivityByTime\s*\(\s*{}\s*,\s*(\d)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)\s*;?",
            regex_escape(&bound)
        ));
        let Ok(date) = NaiveDate::parse_from_str(&date_value, "%Y-%m-%d") else {
            continue;
        };
        let Some(bitmap) = grammar::java_parse_long(&args[7]) else {
            continue;
        };
        let days = (date - semester).num_days();
        let offset = days.div_euclid(7) as i32;
        let weeks: Vec<i32> = (0..64)
            .filter(|bit| bitmap & (1i64 << bit) != 0)
            .map(|bit| bit + offset)
            .collect();
        if weeks.is_empty() || weeks.iter().any(|w| !(1..=64).contains(w)) {
            continue;
        }
        let raw_name = grammar::kotlin_trim(&name_value).to_string();
        let code = raw_name
            .rsplit_once('(')
            .map(|(_, tail)| tail.strip_suffix(')').unwrap_or(tail).to_string())
            .unwrap_or_default();
        let detail = detail_map.get(&code);
        let name = match detail {
            Some(d) => d.name.clone(),
            None => {
                if raw_name.ends_with(')') && code_re.is_match(&code).unwrap_or(false) {
                    grammar::kotlin_trim(raw_name.rsplit_once('(').map(|(h, _)| h).unwrap_or(""))
                        .to_string()
                } else {
                    raw_name.clone()
                }
            }
        };
        let raw_teacher = grammar::kotlin_trim(&teacher_value).to_string();
        let teacher = match detail {
            None => raw_teacher.clone(),
            Some(d) => {
                if grammar::kotlin_trim(&d.teacher).is_empty() || raw_teacher == d.teacher {
                    raw_teacher.clone()
                } else if grammar::kotlin_trim(&raw_teacher).is_empty() {
                    d.teacher.clone()
                } else {
                    format!("{raw_teacher} ({})", d.teacher)
                }
            }
        };
        let location_note = detail
            .map(|d| d.note.clone())
            .filter(|note| note.contains("地点"));
        let room = format!(
            "{}{}",
            grammar::kotlin_trim(&room_value),
            location_note
                .as_ref()
                .map(|n| format!(" ({n})"))
                .unwrap_or_default()
        );
        if grammar::kotlin_trim(&name).is_empty() {
            continue;
        }
        for slot_match in script.matches_regex(&slot) {
            if !(closing + 1..end).contains(&slot_match.range.start) {
                continue;
            }
            let day = slot_match.group(1).parse::<i32>().expect("single digit");
            let Some(start_minute) = grammar::java_parse_int(slot_match.group(2)) else {
                continue;
            };
            let Some(end_minute) = grammar::java_parse_int(slot_match.group(3)) else {
                continue;
            };
            let start_node = periods
                .iter()
                .position(|p| p.0 == start_minute)
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            let end_node = periods
                .iter()
                .position(|p| p.1 == end_minute)
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            if !(1..=7).contains(&day) || start_node <= 0 || end_node < start_node {
                continue;
            }
            for (first, last, parity) in compact_weeks(&weeks) {
                out.push(Course {
                    course_type: parity,
                    start_time: hhmm(start_minute).unwrap_or_default(),
                    end_time: hhmm(end_minute).unwrap_or_default(),
                    credit: detail.map(|d| d.credit).unwrap_or(0.0),
                    note: if location_note.is_none() {
                        detail.map(|d| d.note.clone()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    ..Course::new(
                        &name, &room, &teacher, day, start_node, end_node, first, last,
                    )
                });
            }
        }
    }
    out
}

pub fn parse_week_bitmap(bitmap: &str) -> Option<(i32, i32, i32)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Kotlin bits.matches(...) = matchEntire; anchor both ends.
    let re = RE.get_or_init(|| regex(r"\A(?:[01]{1,30})\z"));
    let bits = grammar::kotlin_trim(bitmap);
    if !re.is_match(bits).unwrap_or(false) {
        return None;
    }
    let weeks: Vec<i32> = bits
        .chars()
        .enumerate()
        .filter(|(_, c)| *c == '1')
        .map(|(i, _)| i as i32 + 1)
        .collect();
    let compact = compact_weeks(&weeks);
    if compact.len() == 1 {
        compact.into_iter().next()
    } else {
        None
    }
}

fn compact_weeks(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    let mut pending: BTreeSet<i32> = weeks.iter().copied().collect();
    let mut result = Vec::new();
    while let Some(&first) = pending.iter().next() {
        let step = if pending.contains(&(first + 1)) {
            1
        } else if pending.contains(&(first + 2)) {
            2
        } else {
            1
        };
        let mut last = first;
        while pending.contains(&(last + step)) {
            last += step;
        }
        let mut week = first;
        while week <= last {
            pending.remove(&week);
            week += step;
        }
        let parity = if step == 2 {
            if first % 2 == 1 {
                1
            } else {
                2
            }
        } else {
            0
        };
        result.push((first, last, parity));
    }
    result
}

pub fn confidence(source: &str) -> i32 {
    let mut hits = 0;
    if regex(RE_COURSE_TABLE).is_match(source).unwrap_or(false) {
        hits += 1;
    }
    if regex(RE_TIME_PAIR).captures_iter(source).count() >= 1 {
        hits += 1;
    }
    if regex(RE_NEW_ACTIVITY).is_match(source).unwrap_or(false)
        && source.contains("addActivityByTime(")
    {
        hits += 1;
    }
    if source.contains("<script") && source.contains("language=\"JavaScript\"") {
        hits += 1;
    }
    match hits {
        h if h >= 4 => 95,
        h if h >= 3 => 80,
        h if h >= 2 => 50,
        h if h >= 1 => 20,
        _ => 0,
    }
}

/// matchedFeatures(:166-175): 逐标记命中顺序固定, 时段数标注计数,
/// 全无命中退回占位守卫标签。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if regex(RE_COURSE_TABLE).is_match(source).unwrap_or(false) {
        hits.push("ecupl-script:r5-newCourseTable".to_string());
    }
    let time_pairs = regex(RE_TIME_PAIR).captures_iter(source).count();
    if time_pairs >= 1 {
        hits.push(format!("ecupl-script:r6-timePairs({time_pairs})"));
    }
    if regex(RE_NEW_ACTIVITY).is_match(source).unwrap_or(false) {
        hits.push("ecupl-script:r7-newActivity".to_string());
    }
    if source.contains("<script") && source.contains("language=\"JavaScript\"") {
        hits.push("ecupl-script:script-language-javascript".to_string());
    }
    if hits.is_empty() {
        hits.push("guard:no-ecupl-script-markers".to_string());
    }
    hits
}
