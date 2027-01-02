//! JwStumParser.kt(42 行, b356e2349)直译: STUM 按周分页收集,
//! 星期键值本身是 JSON 数组字符串(嵌套二次解析); A/B/C → 11/12/13。
//! JSONArray 构造失败对位空结果(registry 捕获口径)。

use serde_json::{Map, Value};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::orgjson;

use super::common as c;

/// (item.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// generateCourseList(:7-38)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(pages) = orgjson::strict_array(source) else {
        return Vec::new();
    };
    let days = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let mut out: Vec<Course> = Vec::new();
    for page in &pages {
        let Some(page) = page.as_object() else {
            continue;
        };
        let Some(data) = c::opt_object(page, "data") else {
            continue;
        };
        let Some(week) = data
            .get("week")
            .map(|v| c::to_int(&orgjson::value_to_string(v)))
            .unwrap_or(None)
            .filter(|w| (1..=366).contains(w))
        else {
            continue;
        };
        let Some(rows) = c::opt_array(data, "data") else {
            continue;
        };
        for row in rows {
            let Some(row) = row.as_object() else { continue };
            // optString("name"): 缺键 → ""(:16)。
            let raw_name = row
                .get("name")
                .map(orgjson::value_to_string)
                .unwrap_or_default();
            let node = match raw_name.as_str() {
                "A" => Some(11),
                "B" => Some(12),
                "C" => Some(13),
                other => c::to_int(other),
            };
            let Some(node) = node.filter(|n| (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(n))
            else {
                continue;
            };
            let start = row
                .get("start_time")
                .map(orgjson::value_to_string)
                .unwrap_or_default();
            let end = row
                .get("end_time")
                .map(orgjson::value_to_string)
                .unwrap_or_default();
            let has_time = Course::is_valid_time_range(&start, &end);
            for (index, day) in days.iter().enumerate() {
                let Some(encoded) = row.get(*day).and_then(Value::as_str) else {
                    continue;
                };
                let Some(items) = orgjson::strict_array(encoded) else {
                    continue;
                };
                for item in &items {
                    let Some(item) = item.as_object() else {
                        continue;
                    };
                    let name = string(item, "f2");
                    if name.is_empty() {
                        continue;
                    }
                    let mut course = Course::new(
                        &name,
                        &string(item, "f4"),
                        &string(item, "f3"),
                        index as i32 + 1,
                        node,
                        node,
                        week,
                        week,
                    );
                    if has_time {
                        course.start_time = start.clone();
                        course.end_time = end.clone();
                    }
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// confidence(:39)。
pub fn confidence(source: &str) -> i32 {
    if source.trim_start().starts_with('[') && source.contains("\"week\"") {
        90
    } else {
        0
    }
}

/// matchedFeatures(:40)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["declared-stum-week-pages".to_string()]
    } else {
        Vec::new()
    }
}
