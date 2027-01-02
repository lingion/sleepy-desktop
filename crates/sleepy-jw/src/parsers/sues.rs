//! JwSuesParser.kt(71 行, b356e2349)直译: SUES south-soft activities,
//! 教室相关的第 3..5 节钟表修正。studentTableVms 复数表 + studentTableVm
//! 单数表; weekIndexes 显式稀疏周集合(任一非法整周拒整条); 尾过滤走
//! undergrad_b::valid 单点 + distinct 保序去重。
//! confidence/matchedFeatures 继承基类 0/空。companion periods 已在
//! periods.rs SUES_PERIODS 落地(本文件不重复)。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;

use super::common as c;
use super::undergrad_b;

/// JSONObject.integer(:49): opt(key)?.toString()?.toIntOrNull()。
fn integer(map: &Map<String, Value>, key: &str) -> Option<i32> {
    c::to_int(&orgjson::value_to_string(map.get(key)?))
}

/// JSONObject.string(:50): opt(key)?.takeUnless { NULL }?.toString().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(value) => orgjson::value_to_string(value),
    }
}

/// generateCourseList(:8-47)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    let mut tables: Vec<&Map<String, Value>> = Vec::new();
    if let Some(Value::Array(values)) = root.get("studentTableVms") {
        for value in values {
            if let Value::Object(table) = value {
                tables.push(table);
            }
        }
    }
    if let Some(Value::Object(table)) = root.get("studentTableVm") {
        tables.push(table);
    }
    let mut output: Vec<Course> = Vec::new();
    for table in tables {
        let Some(Value::Array(activities)) = table.get("activities") else {
            continue;
        };
        for item in activities {
            let Some(item) = item.as_object() else {
                continue;
            };
            let Some(Value::Array(week_values)) = item.get("weekIndexes") else {
                continue;
            };
            // 任一槽位非正整数 → 整条拒绝(:19-23)。
            let mut actual_weeks: Vec<i32> = Vec::new();
            let mut invalid = week_values.is_empty();
            for slot in week_values {
                match c::to_int(&orgjson::value_to_string(slot)).filter(|w| *w > 0) {
                    Some(week) => actual_weeks.push(week),
                    None => {
                        invalid = true;
                        break;
                    }
                }
            }
            if invalid {
                continue;
            }
            let Some(day) = integer(item, "weekday") else {
                continue;
            };
            let Some(start) = integer(item, "startUnit") else {
                continue;
            };
            let Some(end) = integer(item, "endUnit") else {
                continue;
            };
            let name = string(item, "courseName");
            let room = c::trim(&string(item, "room")).to_string();
            let teacher = match item.get("teachers") {
                Some(Value::Array(values)) => values
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                _ => String::new(),
            };
            let first_time = adjusted_time(&room, start, false, &string(item, "startTime"));
            let last_time = adjusted_time(&room, end, true, &string(item, "endTime"));
            let valid_time = Course::is_valid_time_range(&first_time, &last_time);
            let credit = item
                .get("credits")
                .and_then(|v| c::to_float(&orgjson::value_to_string(v)))
                .filter(|f| f.is_finite() && *f >= 0.0)
                .unwrap_or(0.0);
            let note = format!(
                "{}{}",
                string(item, "lessonCode"),
                string(item, "lessonRemark")
            );
            actual_weeks.sort_unstable();
            actual_weeks.dedup();
            for week in actual_weeks {
                let mut course = Course::new(&name, &room, &teacher, day, start, end, week, week);
                if valid_time {
                    course.start_time = first_time.clone();
                    course.end_time = last_time.clone();
                }
                course.credit = credit;
                course.note = note.clone();
                output.push(course);
            }
        }
    }
    let mut out: Vec<Course> = Vec::new();
    for course in output {
        if undergrad_b::valid(&course) && !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

/// adjustedTime(:53-68): A/F/J301 早组、D/E/J303 晚组第 3..5 节固定钟表;
/// 其余节次回退 HH:MM 校验(0..23/0..59), 非法返回空串。
pub fn adjusted_time(room: &str, node: i32, end: bool, fallback: &str) -> String {
    let early = c::match_entire(r"([AF][0-9]{3}|J301)多", room).is_some();
    let late = c::match_entire(r"([DE][0-9]{3}|J303)(多|\(中外教室）)", room).is_some();
    let value: Option<(&str, &str)> = match node {
        3 => Some(if late {
            ("10:15", "10:55")
        } else {
            ("09:55", "10:35")
        }),
        4 => Some(if late {
            ("10:55", "11:35")
        } else if early {
            ("10:40", "11:20")
        } else {
            ("10:35", "11:15")
        }),
        5 => Some(if late {
            ("11:40", "12:20")
        } else {
            ("11:20", "12:00")
        }),
        _ => None,
    };
    if let Some((first, last)) = value {
        return if end { last } else { first }.to_string();
    }
    let Some(groups) = c::match_entire(r"([0-9]{1,2}):([0-9]{2})", c::trim(fallback)) else {
        return String::new();
    };
    let Some(hour) = c::to_int(&groups[1]).filter(|h| (0..=23).contains(h)) else {
        return String::new();
    };
    let Some(minute) = c::to_int(&groups[2]).filter(|m| (0..=59).contains(m)) else {
        return String::new();
    };
    format!("{hour:02}:{minute:02}")
}
