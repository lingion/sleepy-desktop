//! JwCppuParser.kt(35 行, b356e2349)直译: 绝对上课日期 + @ 前双节块号;
//! mondayOf(startDate) 起算周次, 日期缺失整批 Err(IllegalArgumentException)。
//! explicitSchedulePair/JwSourceCalendar.parseDate 单点消费。

use chrono::Datelike;
use serde_json::{Map, Value};

use crate::bounds::explicit_schedule_pair;
use crate::calendar::parse_date;
use crate::clock::monday_of;
use crate::course::Course;
use crate::orgjson;

use super::common as c;

fn err(message: &str) -> String {
    let brief: String = message.chars().take(60).collect();
    format!("IllegalArgumentException: {brief}")
}

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// generateCourseList(:9-31) total 化: 基线异常经 Err 透出。
pub fn generate_result(source: &str) -> Result<Vec<Course>, String> {
    let root = orgjson::strict_object(source).ok_or_else(|| {
        let brief = "A JSONObject text must begin with '{'";
        format!("JSONException: {brief}")
    })?;
    let start = parse_date(Some(&c::opt_string(&root, "startDate")))
        .ok_or_else(|| err("缺少有效的开学日期"))?;
    let monday = monday_of(start);
    let Some(rows) = c::opt_array(&root, "rows") else {
        return Ok(Vec::new());
    };
    let mut out: Vec<Course> = Vec::new();
    for row in rows {
        let Some(row) = row.as_object() else { continue };
        let name = string(row, "KCMC");
        if name.is_empty() {
            continue;
        }
        let date = parse_date(Some(&c::opt_string(row, "SKRQ")))
            .ok_or_else(|| err("课程缺少有效的上课日期"))?;
        let days = (date - monday).num_days();
        if !(0..366 * 7).contains(&days) {
            continue;
        }
        let week = (days / 7 + 1) as i32;
        let Some(block_raw) = row.get("JC").and_then(Value::as_str) else {
            continue;
        };
        let before = block_raw.split('@').next().unwrap_or("");
        let Some(block) = c::to_int(c::trim(before)) else {
            continue;
        };
        let Some((first, last)) = explicit_schedule_pair(block) else {
            continue;
        };
        let credit = row
            .get("XF")
            .map(|v| c::to_float(&orgjson::value_to_string(v)))
            .unwrap_or(None)
            .filter(|f| f.is_finite() && *f >= 0.0)
            .unwrap_or(0.0);
        let course = Course {
            credit,
            ..Course::new(
                &name,
                &string(row, "DDMC"),
                &string(row, "JS"),
                date.weekday().number_from_monday() as i32,
                first,
                last,
                week,
                week,
            )
        };
        if !out.contains(&course) {
            out.push(course);
        }
    }
    Ok(out)
}

/// generateCourseList 的 total 入口。
pub fn generate(source: &str) -> Vec<Course> {
    generate_result(source).unwrap_or_default()
}

/// confidence(:33)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"startDate\"") && source.contains("\"SKRQ\"") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:34)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["CPPU/startDate/SKRQ".to_string()]
    } else {
        Vec::new()
    }
}
