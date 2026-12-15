//! WakeUpCompat.parseChaoxing(JwWakeUpCompatParsers.kt:480-502)对位。
//! JwChaoxingLegacyParser(:1387-1389): parseChaoxing 空则回退父类 markers 链。

use serde_json::Value;

use super::course::JwCourse;
use super::grammar;
use super::helpers::{ascii_number_runs, kotlin_is_blank, parse_json, strip_markup};
use super::orgjson;

/// org.json JSONObject.optInt(key, default): Number 截断, 字符串尝试 parseInt, 否则默认。
fn opt_int(map: &serde_json::Map<String, Value>, key: &str, default: i32) -> i32 {
    match map.get(key) {
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i as i32
            } else {
                n.as_f64().map(|f| f as i32).unwrap_or(default)
            }
        }
        Some(Value::String(s)) => grammar::java_parse_int(s).unwrap_or(default),
        _ => default,
    }
}

pub fn parse_chaoxing(source: &str) -> Vec<JwCourse> {
    let root = parse_json(source);
    let rows: Vec<Value> = match &root {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::Object(map)) => match orgjson::opt_object(map, "data")
            .and_then(|d| orgjson::opt_array(d, "kckbData"))
            .or_else(|| orgjson::opt_array(map, "kckbData"))
        {
            Some(items) => items.clone(),
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for row in &rows {
        let Value::Object(map) = row else { continue };
        let name = strip_markup(&orgjson::opt_string(map, "kcmc"));
        let Some(day) = grammar::java_parse_int(&orgjson::opt_string(map, "xq")) else {
            continue;
        };
        let node = opt_int(map, "djc", 0);
        if kotlin_is_blank(&name) || !(1..=7).contains(&day) || node < 1 {
            continue;
        }
        let course_type = grammar::java_parse_int(&orgjson::opt_string(map, "zctype")).unwrap_or(0);
        for token in orgjson::opt_string(map, "zc").split(',') {
            let head = token.split('(').next().unwrap_or("");
            let head = head.split('（').next().unwrap_or("");
            let weeks: Vec<i32> = ascii_number_runs(head)
                .into_iter()
                .filter_map(grammar::java_parse_int)
                .collect();
            if !weeks.is_empty() {
                out.push(JwCourse {
                    course_type,
                    ..JwCourse::new(
                        &name,
                        &strip_markup(&orgjson::opt_string(map, "croommc")),
                        &strip_markup(&orgjson::opt_string(map, "tmc")),
                        day,
                        node,
                        node,
                        weeks[0],
                        weeks.get(1).copied().unwrap_or(weeks[0]),
                    )
                });
            }
        }
    }
    out
}

pub const MARKERS: [&str; 4] = [
    "kckbData",
    "LessonArray",
    "queryKbForGrdb",
    "Powered by ChaoXing",
];

/// JwChaoxingLegacyParser.generateCourseList。
pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_chaoxing(source);
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}
