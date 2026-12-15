//! JwBuaaParser.kt(50 行, b356e2349)直译: 北航 arrangedList 布局。
//! 每教师保留自己的周段与地点段; 双形态 detail 文本:
//! 教师[周段] 列表(残余非空整体拒) / 周段前置 + 教师[备注] 教室;
//! titleDetail[8] 为 note; credit 非有限/负值归 0; distinct 保序收尾。
//! 基类 confidence/matchedFeatures 未覆写(恒 0/空)。

use serde_json::Value;

use crate::course::Course;
use crate::orgjson;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// JSONObject.text(:49): isNull → "", 否则 optString trim。
fn text_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(v) => c::trim(&orgjson::value_to_string(v)).to_string(),
    }
}

struct Segment {
    teacher: String,
    room: String,
    weeks: String,
}

/// substringBefore(char): 找不到返回原串。
fn substring_before(s: &str, delim: char) -> &str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// generateCourseList(:7-46)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    let Some(datas) = root.get("datas").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(records) = datas.get("arrangedList").and_then(Value::as_array) else {
        return Vec::new();
    };
    let teacher_first = c::java_regex(r"^.+\[[0-9].*周(?:\([单双]\))*]");
    let pair_re = c::java_regex(r"([^\[\]]+)\[([^]]+)]");
    let week_first = c::java_regex(r"^[0-9].*周");
    let week_token = c::java_regex(r"[0-9]周(?:\([单双]\))?");
    let ws_re = c::java_regex(r"\s+");
    let mut output: Vec<Course> = Vec::new();
    for record_value in records {
        let Some(record) = record_value.as_object() else {
            continue;
        };
        let name = text_of(record, "courseName");
        let Some(day) = c::to_int(&text_of(record, "dayOfWeek")) else {
            continue;
        };
        let Some(first) = c::to_int(&text_of(record, "beginSection")) else {
            continue;
        };
        let Some(last) = c::to_int(&text_of(record, "endSection")) else {
            continue;
        };
        if name.is_empty() || !(1..=7).contains(&day) || first < 1 || last < first {
            continue;
        }
        let start_time = text_of(record, "beginTime");
        let end_time = text_of(record, "endTime");
        if (!start_time.is_empty() || !end_time.is_empty())
            && !Course::is_valid_time_range(&start_time, &end_time)
        {
            continue;
        }
        let credit = c::to_float(&text_of(record, "credit"))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let Some(details) = record.get("cellDetail").and_then(Value::as_array) else {
            continue;
        };
        let title = record.get("titleDetail").and_then(Value::as_array);
        let note = match title.and_then(|t| t.get(8)) {
            None | Some(Value::Null) => String::new(),
            Some(v) => c::trim(&orgjson::value_to_string(v)).to_string(),
        };
        for detail_value in details {
            let Some(detail) = detail_value.as_object() else {
                continue;
            };
            let text = text_of(detail, "text");
            let segments: Vec<Segment> = if teacher_first.is_match(&text).unwrap_or(false) {
                let matches: Vec<_> = pair_re
                    .captures_iter(&text)
                    .filter_map(|m| m.ok())
                    .collect();
                let remainder = c::trim(&pair_re.replace_all(&text, "")).to_string();
                if !remainder.is_empty() {
                    Vec::new()
                } else {
                    matches
                        .iter()
                        .map(|m| Segment {
                            teacher: c::trim(&m[1]).to_string(),
                            room: String::new(),
                            weeks: m[2].to_string(),
                        })
                        .collect()
                }
            } else if week_first.is_match(&text).unwrap_or(false) {
                let last_week = week_token.find_iter(&text).filter_map(|m| m.ok()).last();
                let Some(last_week) = last_week else { continue };
                // Kotlin substring(0, range.last+1) 与字节切片同一字符边界。
                let weeks = text[..last_week.end()].to_string();
                let rest: Vec<&str> = ws_re
                    .split(c::trim(&text[last_week.end()..]))
                    .filter_map(|it| it.ok())
                    .filter(|it| !it.is_empty())
                    .collect();
                if rest.is_empty() {
                    Vec::new()
                } else {
                    vec![Segment {
                        teacher: substring_before(rest[0], '[').to_string(),
                        room: rest.get(1).copied().unwrap_or("").to_string(),
                        weeks,
                    }]
                }
            } else {
                Vec::new()
            };
            for segment in segments {
                for (start, end, parity) in school_week_ranges(&segment.weeks, false) {
                    if (start..=end).all(|it| parity != 0 && it % 2 != parity % 2) {
                        continue;
                    }
                    let room = if c::is_blank(&segment.room) {
                        text_of(record, "placeName")
                    } else {
                        segment.room.clone()
                    };
                    let mut course =
                        Course::new(&name, &room, &segment.teacher, day, first, last, start, end);
                    course.course_type = parity;
                    course.start_time = start_time.clone();
                    course.end_time = end_time.clone();
                    course.credit = credit;
                    course.note = note.clone();
                    output.push(course);
                }
            }
        }
    }
    let mut distinct: Vec<Course> = Vec::new();
    for course in output {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    distinct
}

/// JwParser 基类默认(:41)。
pub fn confidence(_source: &str) -> i32 {
    0
}

/// JwParser 基类默认(:47)。
pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
