//! JwAhmuParser.kt(26 行, b356e2349)直译: AHNUInfo 字段,
//! skcd 是长度、jsz 是闭区间终点; explicitScheduleEnd 单点消费 bounds。
//! JSONArray 构造失败(基线抛 JSONException)对位空结果(registry 捕获口径)。

use serde_json::{Map, Value};

use crate::bounds::explicit_schedule_end;
use crate::course::Course;
use crate::orgjson;

use super::common as c;

/// row.opt(key)?.toString()?.toIntOrNull()(:11)。
fn number(map: &Map<String, Value>, key: &str) -> Option<i32> {
    c::to_int(&orgjson::value_to_string(map.get(key)?))
}

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// generateCourseList(:7-23)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(rows) = orgjson::strict_array(source) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in &rows {
        let Some(row) = row.as_object() else { continue };
        let name = string(row, "kcmc");
        if name.is_empty() {
            continue;
        }
        let Some(day) = number(row, "xqj").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(first) = number(row, "sjd").filter(|n| *n > 0) else {
            continue;
        };
        let Some(length) = number(row, "skcd").filter(|n| *n > 0) else {
            continue;
        };
        let Some(last) = explicit_schedule_end(first, length) else {
            continue;
        };
        let Some(from) = number(row, "qsz").filter(|w| (1..=366).contains(w)) else {
            continue;
        };
        let Some(to) = number(row, "jsz").filter(|w| (from..=366).contains(w)) else {
            continue;
        };
        let course = Course::new(
            &name,
            &string(row, "jsmc"),
            &string(row, "xm"),
            day,
            first,
            last,
            from,
            to,
        );
        if !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

/// confidence(:24)。
pub fn confidence(source: &str) -> i32 {
    if source.trim_start().starts_with('[')
        && source.contains("\"qsz\"")
        && source.contains("\"skcd\"")
    {
        90
    } else {
        0
    }
}

/// matchedFeatures(:25)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["AHNUInfo/qsz/jsz/skcd".to_string()]
    } else {
        Vec::new()
    }
}
