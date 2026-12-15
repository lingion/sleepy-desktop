//! JwXbellsoftParser.kt(b356e2349)对位 — JZHandCourseInfoItem JSON:
//! djj 是单节; dsz 1 单周, 2 每周, 其余双周(WakeUp 反转语义)。

use serde_json::Value;

use super::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use super::course::JwCourse;
use super::grammar;
use super::helpers::kotlin_is_blank;
use super::orgjson;
use super::weeks::merge_course_weeks;

pub fn generate(source: &str) -> Vec<JwCourse> {
    // 基线 JwXbellsoftParser.kt:9 runCatching { JSONArray(source) }.getOrNull()
    // = 安卓 API35 JSONTokener 构造语义: 对象尾逗号/NaN 等词法异常 → 整表回退
    // (G9: 旧 strict_array 是 JVM 词法, 会收尾逗号产课, 与基线分歧)。
    let Some((rows, _)) = orgjson::android_array_construct(source) else {
        return Vec::new();
    };
    let mut courses = Vec::new();
    for row in &rows {
        let Some(map) = row.as_object() else { continue };
        let text = |key: &str| -> String {
            match map.get(key) {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            }
        };
        let integer = |key: &str| -> Option<i32> {
            let v = map.get(key).filter(|v| !v.is_null())?;
            let text_value = orgjson::value_to_string(v);
            let t = grammar::kotlin_trim(&text_value);
            static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
            let re = RE.get_or_init(|| grammar::match_entire(r"-?[0-9]+"));
            if !re.is_match(t).unwrap_or(false) {
                return None;
            }
            grammar::java_parse_int(t)
        };
        let name = text("kcmc");
        let Some(day) = integer("xqj") else { continue };
        let Some(node) = integer("djj") else { continue };
        let Some(code) = integer("dsz") else { continue };
        if kotlin_is_blank(&name)
            || !(1..=7).contains(&day)
            || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node)
        {
            continue;
        }
        let parity = match code {
            1 => 1,
            2 => 0,
            _ => 2,
        };
        let qmz = text("qmz");
        let tokens: Vec<&str> = qmz
            .split([';', '；'])
            .filter(|t| !kotlin_is_blank(t))
            .collect();
        if tokens.is_empty() {
            continue;
        }
        static TOKEN: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
        let token_re =
            TOKEN.get_or_init(|| grammar::match_entire(r"\s*([0-9]+)(?:\s*-\s*([0-9]+))?\s*"));
        let ranges: Vec<Option<(i32, i32)>> = tokens
            .iter()
            .map(|token| {
                let caps = token_re.captures(token).ok().flatten()?;
                let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                let first = grammar::java_parse_int(g(1));
                let last_text = if g(2).is_empty() { g(1) } else { g(2) };
                let last = grammar::java_parse_int(last_text);
                match (first, last) {
                    (Some(f), Some(l)) if (1..=366).contains(&f) && (f..=366).contains(&l) => {
                        Some((f, l))
                    }
                    _ => None,
                }
            })
            .collect();
        if ranges.iter().any(Option::is_none) {
            continue;
        }
        for (first, last) in ranges.into_iter().flatten() {
            if !(first..=last).any(|w| parity == 0 || w % 2 == parity % 2) {
                continue;
            }
            courses.push(JwCourse {
                course_type: parity,
                ..JwCourse::new(
                    &name,
                    &text("skdd"),
                    &text("jsxm"),
                    day,
                    node,
                    node,
                    first,
                    last,
                )
            });
        }
    }
    let courses = super::helpers::distinct_courses(courses);
    // groupBy copy(startWeek=1,endWeek=1,type=0) → 周无重叠保留原段, 有重叠并入并集。
    use indexmap::IndexMap;
    let key_of = |c: &JwCourse| {
        (
            c.name.clone(),
            c.room.clone(),
            c.teacher.clone(),
            c.day,
            c.start_node,
            c.end_node,
            c.start_time.clone(),
            c.end_time.clone(),
            c.credit.to_bits(),
            c.note.clone(),
        )
    };
    let mut groups: IndexMap<_, Vec<JwCourse>> = IndexMap::new();
    for c in courses {
        groups.entry(key_of(&c)).or_default().push(c);
    }
    let mut out = Vec::new();
    for (_, group) in groups {
        let mut weeks: Vec<i32> = Vec::new();
        for c in &group {
            for w in c.start_week..=c.end_week {
                if c.course_type == 0 || w % 2 == c.course_type % 2 {
                    weeks.push(w);
                }
            }
        }
        let distinct_len = {
            let mut s = weeks.clone();
            s.sort_unstable();
            s.dedup();
            s.len()
        };
        if weeks.len() == distinct_len {
            out.extend(group);
        } else {
            out.extend(merge_course_weeks(&group));
        }
    }
    out
}
