//! JwRucParser.kt(44 行, b356e2349)直译: course/schoolHours 对象,
//! quittingTime 是时长非末节; schoolHours 按节次索引, 缺桶不位移
//! 不造半钟点; 全区间钟点齐备才带 startTime/endTime。
//! JwScriptJson.find/explicitScheduleEnd/schoolWeekRanges 单点消费。

use serde_json::Value;

use crate::bounds::explicit_schedule_end;
use crate::course::Course;
use crate::script::json as script_json;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// data(:7-12): 首个 course+schoolHours 双数组对象字面量。
fn find_data(source: &str) -> Option<Value> {
    let literal = script_json::find(source, |literal| {
        literal
            .value
            .as_object()
            .map(|root| {
                c::opt_array(root, "course").is_some()
                    && c::opt_array(root, "schoolHours").is_some()
            })
            .unwrap_or(false)
    })?;
    literal.value.as_object()?;
    Some(literal.value)
}

/// padStart(5, '0'): UTF-16 长度补零(钟点文本全 ASCII 按 char 同值)。
fn pad_start_5(text: &str) -> String {
    let len = text.chars().count();
    if len >= 5 {
        text.to_string()
    } else {
        format!("{}{text}", "0".repeat(5 - len))
    }
}

/// generateCourseList(:14-40)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = find_data(source) else {
        return Vec::new();
    };
    let root = root.as_object().expect("checked");
    let Some(hours) = c::opt_array(root, "schoolHours") else {
        return Vec::new();
    };
    let clocks: Vec<Option<(String, String)>> = hours
        .iter()
        .map(|hour| {
            let raw = match hour {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => crate::orgjson::value_to_string(other),
            };
            let parts: Vec<String> = raw.split('~').map(|p| pad_start_5(c::trim(p))).collect();
            if parts.len() == 2 && Course::is_valid_time_range(&parts[0], &parts[1]) {
                Some((parts[0].clone(), parts[1].clone()))
            } else {
                None
            }
        })
        .collect();
    let Some(courses) = c::opt_array(root, "course") else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in courses {
        let Some(row) = row.as_object() else { continue };
        let name = c::trim(&c::opt_string(row, "title")).to_string();
        let Some(day) = c::to_int(c::trim(&c::opt_string(row, "week"))) else {
            continue;
        };
        let Some(first) = c::to_int(c::trim(&c::opt_string(row, "start"))) else {
            continue;
        };
        let Some(length) = c::to_int(c::trim(&c::opt_string(row, "quittingTime"))) else {
            continue;
        };
        if name.is_empty() || !(1..=7).contains(&day) {
            continue;
        }
        let Some(last) = explicit_schedule_end(first, length) else {
            continue;
        };
        let clock_at = |node: i32| -> Option<&(String, String)> {
            if node < 1 {
                None
            } else {
                clocks.get((node - 1) as usize).and_then(|c| c.as_ref())
            }
        };
        let start = clock_at(first).map(|c| c.0.clone()).unwrap_or_default();
        let end = clock_at(last).map(|c| c.1.clone()).unwrap_or_default();
        let complete_clock = (first..=last).all(|node| clock_at(node).is_some())
            && Course::is_valid_time_range(&start, &end);
        let place = c::opt_string(row, "place");
        let room = c::trim(place.split_once("地点：").map(|x| x.1).unwrap_or(&place)).to_string();
        let teacher_raw = c::opt_string(row, "teacher");
        let teacher = c::trim(
            teacher_raw
                .split_once("教师：")
                .map(|x| x.1)
                .unwrap_or(&teacher_raw),
        )
        .to_string();
        for (from, to, parity) in school_week_ranges(&c::opt_string(row, "weekly"), true) {
            let mut course = Course::new(&name, &room, &teacher, day, first, last, from, to);
            course.course_type = parity;
            if complete_clock {
                course.start_time = start.clone();
                course.end_time = end.clone();
            }
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:42)。
pub fn confidence(source: &str) -> i32 {
    if find_data(source).is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:43)。
pub fn matched_features(source: &str) -> Vec<String> {
    if find_data(source).is_some() {
        vec!["ruc-course".to_string(), "schoolHours".to_string()]
    } else {
        Vec::new()
    }
}
