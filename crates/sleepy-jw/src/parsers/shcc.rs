//! JwShccParser.kt(34 行, b356e2349)直译: 课行内嵌 JSON 数组,
//! 教师括号内是每次会面的周列表; JwScriptJson.find 按 schema 取字面量,
//! explicitScheduleEnd/schoolWeekRanges 单点消费。

use serde_json::{Map, Value};

use crate::bounds::explicit_schedule_end;
use crate::course::Course;
use crate::orgjson;
use crate::script::json as script_json;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// number(key) = row.opt(key)?.toString()?.toIntOrNull()。
fn number(map: &Map<String, Value>, key: &str) -> Option<i32> {
    let raw = orgjson::value_to_string(map.get(key)?);
    c::to_int(&raw)
}

/// data(:7-12): 首个含 kcS/js/xqj/djj/skcd 全键行的 JSON 数组字面量。
fn find_rows(source: &str) -> Option<Vec<Value>> {
    let literal = script_json::find(source, |literal| {
        let Some(rows) = literal.value.as_array() else {
            return false;
        };
        rows.iter().any(|row| {
            row.as_object()
                .map(|row| {
                    ["kcS", "js", "xqj", "djj", "skcd"]
                        .iter()
                        .all(|k| row.contains_key(*k))
                })
                .unwrap_or(false)
        })
    })?;
    literal.value.as_array().cloned()
}

/// generateCourseList(:13-31)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(rows) = find_rows(source) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in &rows {
        let Some(row) = row.as_object() else { continue };
        let name = string(row, "kcS");
        if name.is_empty() {
            continue;
        }
        let Some(day) = number(row, "xqj").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(first) = number(row, "djj") else {
            continue;
        };
        let Some(length) = number(row, "skcd") else {
            continue;
        };
        let Some(last) = explicit_schedule_end(first, length) else {
            continue;
        };
        let Some(js) = row.get("js").and_then(Value::as_str) else {
            continue;
        };
        let teacher_weeks = c::trim(js).replace('（', "(").replace('）', ")");
        let Some(m) = c::match_entire(r"([^()]*)\((.*)\)", &teacher_weeks) else {
            continue;
        };
        let teacher = c::trim(&m[1]).to_string();
        let room = string(row, "jsmc");
        for (from, to, parity) in school_week_ranges(&m[2], false) {
            let mut course = Course::new(&name, &room, &teacher, day, first, last, from, to);
            course.course_type = parity;
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:32)。
pub fn confidence(source: &str) -> i32 {
    if find_rows(source).is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:33)。
pub fn matched_features(source: &str) -> Vec<String> {
    if find_rows(source).is_some() {
        vec!["shcc-course-schema".to_string()]
    } else {
        Vec::new()
    }
}
