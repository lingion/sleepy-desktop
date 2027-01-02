//! JwGdbhParser.kt(25 行, b356e2349)直译: GDBH 的 week 是星期,
//! seq 是双节槽(1..6)不是节次号; xf 学分须有限非负否则归 0。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;

use super::common as c;

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// row.opt(key)?.toString()?.toIntOrNull()(:12)。
fn integer(map: &Map<String, Value>, key: &str) -> Option<i32> {
    c::to_int(&orgjson::value_to_string(map.get(key)?))
}

/// generateCourseList(:7-22)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    let Some(rows) = c::opt_array(&root, "data") else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in rows {
        let Some(row) = row.as_object() else { continue };
        let name = string(row, "cname");
        if name.is_empty() {
            continue;
        }
        let Some(day) = integer(row, "week").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(pair) = integer(row, "seq").filter(|p| (1..=6).contains(p)) else {
            continue;
        };
        let Some(from) = integer(row, "startweek").filter(|w| (1..=366).contains(w)) else {
            continue;
        };
        let Some(to) = integer(row, "endweek").filter(|w| (from..=366).contains(w)) else {
            continue;
        };
        let credit = row
            .get("xf")
            .map(|v| c::to_float(&orgjson::value_to_string(v)))
            .unwrap_or(None)
            .filter(|f| f.is_finite() && *f >= 0.0)
            .unwrap_or(0.0);
        let mut course = Course::new(
            &name,
            &string(row, "croomno"),
            &string(row, "name"),
            day,
            pair * 2 - 1,
            pair * 2,
            from,
            to,
        );
        course.credit = credit;
        if !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

/// confidence(:23)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"cname\"") && source.contains("\"seq\"") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:24)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["GDBH/data/seq".to_string()]
    } else {
        Vec::new()
    }
}
