//! JwFstvcParser.kt(26 行, b356e2349)直译: 序列化键与上游模型属性名
//! 不同, 每行一周; _nodesLi 是上游序列化缓存, 永不是权威节次字段。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;
use crate::week_ranges::school_node_ranges;

use super::common as c;

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// row.opt(key)?.toString()?.toIntOrNull()。
fn number(map: &Map<String, Value>, key: &str) -> Option<i32> {
    c::to_int(&orgjson::value_to_string(map.get(key)?))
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
        let Some(week) = number(row, "zc").filter(|w| (1..=366).contains(w)) else {
            continue;
        };
        let Some(day) = number(row, "xqs").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        // jcshow 必须是字符串(:15)。
        let Some(nodes) = row.get("jcshow").and_then(Value::as_str) else {
            continue;
        };
        let room = string(row, "skcdmc");
        let teacher = string(row, "skjsxm");
        let note = string(row, "sknl");
        for (first, last) in school_node_ranges(nodes) {
            let mut course = Course::new(&name, &room, &teacher, day, first, last, week, week);
            course.note = note.clone();
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:24)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"jcshow\"") && source.contains("\"xqs\"") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:25)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["FSTVC/jcshow/zc/xqs".to_string()]
    } else {
        Vec::new()
    }
}
