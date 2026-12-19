//! JwUstcParser.kt(74 行, b356e2349)直译: USTC studentTableVm.activities。
//! lessonCode 只是课程标识, 永不当节次用; 显式 startUnit/endUnit 权威;
//! 纯钟点行保留源钟点(占位节次 1..1); weeksStr 交 eams5 parseWeekRanges
//! 单点消费(")周"→")" 预剥); 周界 1..366 任一段越界整行拒。
//! 上游协议参考 1970633640/USTC-timetable-to-ics 与 USTC-XeF2/pyustc(MIT),
//! 仅字段映射。

use serde_json::Value;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::parity::adjusted_range;

use super::common as c;
use super::eams5;

/// kotlinx Json { isLenient } total 化入口(qz_app 同款记档)。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(source).ok()
}

/// JsonPrimitive.contentOrNull: 字符串/数字/布尔内容文本, null/容器 None。
fn primitive_content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// JsonObject.str(:74): contentOrNull trim orEmpty。
fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(primitive_content)
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// generateCourseList(:20-63)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(table) = root.get("studentTableVm").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(activities) = table.get("activities").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for element in activities {
        let Some(activity) = element.as_object() else {
            continue;
        };
        let name = str_of(activity, "courseName");
        if name.is_empty() {
            continue;
        }
        let Some(day) = c::to_int(&str_of(activity, "weekday")).filter(|d| (1..=7).contains(d))
        else {
            continue;
        };
        let start_time = str_of(activity, "startDate");
        let end_time = str_of(activity, "endDate");
        let has_time = Course::is_valid_time_range(&start_time, &end_time);
        if (!start_time.is_empty() || !end_time.is_empty()) && !has_time {
            continue;
        }
        let nodes = if activity.contains_key("startUnit") || activity.contains_key("endUnit") {
            let Some(first) = c::to_int(&str_of(activity, "startUnit")) else {
                continue;
            };
            let Some(last) = c::to_int(&str_of(activity, "endUnit")) else {
                continue;
            };
            if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
                || !(first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last)
            {
                continue;
            }
            (first, last)
        } else {
            if !has_time {
                continue;
            }
            // 占位坐标; ownTime 保留源钟点。
            (1, 1)
        };
        let weeks_str = str_of(activity, "weeksStr").replace(")周", ")");
        let weeks = eams5::parse_week_ranges(&weeks_str);
        if weeks
            .iter()
            .any(|(first, last, _)| !(1..=366).contains(first) || !(*first..=366).contains(last))
        {
            continue;
        }
        let plain_teachers: Vec<String> = activity
            .get("teachers")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(primitive_content)
                    .map(|s| c::trim(&s).to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let teachers = if plain_teachers.is_empty() {
            let deep: Vec<String> = activity
                .get("teacherDeepVms")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|it| it.as_object()?.get("person")?.as_object())
                        .map(|person| str_of(person, "nameZh"))
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let joined = deep.join(" ");
            if joined.is_empty() {
                str_of(activity, "teachers")
            } else {
                joined
            }
        } else {
            plain_teachers.join(" ")
        };
        let room = {
            let r = str_of(activity, "room");
            if r.is_empty() {
                str_of(activity, "customPlace")
            } else {
                r
            }
        };
        let credit = c::to_float(&str_of(activity, "credits"))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let note = format!(
            "{}{}",
            str_of(activity, "lessonCode"),
            str_of(activity, "lessonRemark")
        );
        for (first, last, parity) in weeks {
            let (sw, ew) = adjusted_range(first, last, parity);
            let mut course = Course::new(&name, &room, &teachers, day, nodes.0, nodes.1, sw, ew);
            course.course_type = parity;
            course.start_time = start_time.clone();
            course.end_time = end_time.clone();
            course.credit = credit;
            course.note = note.clone();
            out.push(course);
        }
    }
    // distinct(): 保序全局去重。
    let mut distinct: Vec<Course> = Vec::new();
    for course in out {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    distinct
}

/// hasTable(:69-71)。
fn has_table(source: &str) -> bool {
    parse_root(source)
        .as_ref()
        .and_then(Value::as_object)
        .map(|root| {
            root.get("studentTableVm")
                .map(Value::is_object)
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

/// confidence(:65)。
pub fn confidence(source: &str) -> i32 {
    if has_table(source) {
        90
    } else {
        0
    }
}

/// matchedFeatures(:67)。
pub fn matched_features(source: &str) -> Vec<String> {
    if has_table(source) {
        vec!["studentTableVm".to_string()]
    } else {
        Vec::new()
    }
}
