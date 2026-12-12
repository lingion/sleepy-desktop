//! WakeUpCompat.parseCumtb(JwWakeUpCompatParsers.kt:504-540)对位。
//! JwCumtbParser(:1396-1398): parseCumtb 空则回退父类 markers 链。
//! WakeUp 6.6.2 o000O0: 未知 lessonId 保留发生行与真实时刻, 课名落 "未知"。

use std::collections::HashMap;

use serde_json::Value;

use super::course::JwCourse;
use super::grammar;
use super::helpers::{duration_to_nodes, kotlin_is_blank, parse_json, time_to_node};
use super::orgjson;

fn integer(map: &serde_json::Map<String, Value>, key: &str) -> Option<i32> {
    let v = map.get(key)?;
    if v.is_null() {
        return None;
    }
    grammar::java_parse_int(&orgjson::value_to_string(v))
}

fn clock(value: i32) -> String {
    let padded = format!("{value:04}");
    format!("{}:{}", &padded[..2], &padded[2..])
}

pub fn parse_cumtb(source: &str) -> Vec<JwCourse> {
    let root = parse_json(source);
    let Some(payload) = root.as_ref().and_then(Value::as_object).and_then(|m| orgjson::opt_object(m, "result")) else {
        return Vec::new();
    };
    let mut names: HashMap<i32, String> = HashMap::new();
    let empty = Vec::new();
    let lessons = orgjson::opt_array(payload, "lessonList").unwrap_or(&empty);
    for lesson in lessons {
        let Some(map) = lesson.as_object() else { continue };
        if let Some(id) = map.get("id").filter(|v| !v.is_null()).and_then(|v| grammar::java_parse_int(&orgjson::value_to_string(v))) {
            names.insert(
                id,
                if orgjson::is_null(map, "courseName") { String::new() } else { orgjson::opt_string(map, "courseName") },
            );
        }
    }
    let Some(schedules) = orgjson::opt_array(payload, "scheduleList") else { return Vec::new() };
    let mut out = Vec::new();
    for row in schedules {
        let Some(map) = row.as_object() else { continue };
        let Some(lesson_id) = integer(map, "lessonId") else { continue };
        let raw_name = names.get(&lesson_id).cloned().unwrap_or_default();
        let name = if kotlin_is_blank(&raw_name) { "未知".to_string() } else { raw_name };
        let Some(day) = integer(map, "weekday") else { continue };
        let Some(week) = integer(map, "weekIndex") else { continue };
        let Some(start_time) = integer(map, "startTime") else { continue };
        let Some(end_time) = integer(map, "endTime") else { continue };
        let actual_start = clock(start_time);
        let actual_end = clock(end_time);
        if !JwCourse::is_valid_time_range(&actual_start, &actual_end) {
            continue;
        }
        let start = time_to_node(start_time);
        if !(1..=7).contains(&day) || week < 1 || start < 1 {
            continue;
        }
        let count = duration_to_nodes(start_time, end_time);
        let room = orgjson::opt_object(map, "room")
            .map(|r| if orgjson::is_null(r, "nameZh") { String::new() } else { orgjson::opt_string(r, "nameZh") })
            .unwrap_or_default();
        let teacher = if orgjson::is_null(map, "personName") { String::new() } else { orgjson::opt_string(map, "personName") };
        out.push(JwCourse {
            start_time: actual_start,
            end_time: actual_end,
            ..JwCourse::new(&name, &room, &teacher, day, start, start + count - 1, week, week)
        });
    }
    out
}

pub const MARKERS: [&str; 4] = ["eams5-student", "schedule-table", "course-table", "cumtb"];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_cumtb(source);
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}
