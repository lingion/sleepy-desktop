//! JwScuParser.kt(151 行, b356e2349)直译: 四川大学自建门户 mobile JSON。
//! dateList[].selectCourseList[] → timeAndPlaceList[];
//! weekDescription 保留单/双标记(上游 replaceAll 剥掉属上游显示缺陷),
//! 端点按 Sleepy 单双修正(adjustedStart>ew 丢段); classDay 0..6 → 1..7
//! (上游 day==8→1 罕见死路不复刻); continuingSession 缺省 1 显式非法拒。
//! 上游协议形态参考 Z-P-J/ScuTimetable(无 license), 仅字段映射。

use serde_json::Value;

use crate::bounds::explicit_schedule_end;
use crate::course::Course;

use super::common as c;

/// kotlinx Json { isLenient } total 化入口(qz_app 同款记档)。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(source).ok()
}

/// JsonPrimitive.contentOrNull trim orEmpty(:150-152)。
fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    let content = match map.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    };
    content.map(|s| c::trim(&s).to_string()).unwrap_or_default()
}

/// extractParity(:95-104): 单/双限定词剥净, parity 0/1/2。
pub(crate) fn extract_parity(s: &str) -> (i32, String) {
    let parity = if s.contains('单') {
        1
    } else if s.contains('双') {
        2
    } else {
        0
    };
    let clean = s
        .replace('（', "(")
        .replace('）', ")")
        .replace("(单)", "")
        .replace("(双)", "");
    (parity, clean)
}

/// parseWeeks(:110-127): 剥非数字/横/逗后展开(同上游 replaceAll)。
pub(crate) fn parse_weeks(s: &str) -> Vec<(i32, i32)> {
    if c::is_blank(s) {
        return Vec::new();
    }
    let clean: String = s
        .chars()
        .filter(|ch| ch.is_ascii_digit() || *ch == '-' || *ch == ',')
        .collect();
    if c::is_blank(&clean) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for seg in clean.split(',').map(c::trim).filter(|s| !s.is_empty()) {
        if seg.contains('-') {
            let parts: Vec<&str> = seg.splitn(2, '-').map(c::trim).collect();
            let Some(a) = c::to_int(parts.first().copied().unwrap_or("")) else {
                continue;
            };
            let b = c::to_int(parts.get(1).copied().unwrap_or("")).unwrap_or(a);
            out.push((a, b));
        } else {
            let Some(v) = c::to_int(seg) else { continue };
            out.push((v, v));
        }
    }
    out
}

/// generateCourseList(:35-88)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(date_list) = root.get("dateList").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for group in date_list {
        let Some(select_list) = group
            .as_object()
            .and_then(|g| g.get("selectCourseList"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for el in select_list {
            let Some(course) = el.as_object() else {
                continue;
            };
            let name = str_of(course, "courseName");
            if name.is_empty() {
                continue;
            }
            let teacher = str_of(course, "attendClassTeacher");
            let Some(tp_list) = course.get("timeAndPlaceList").and_then(Value::as_array) else {
                continue;
            };
            for tp_el in tp_list {
                let Some(tp) = tp_el.as_object() else {
                    continue;
                };
                let room = format!(
                    "{}{}",
                    str_of(tp, "teachingBuildingName"),
                    str_of(tp, "classroomName")
                );
                let week_desc = str_of(tp, "weekDescription");
                let Some(start_node) = c::to_int(&str_of(tp, "classSessions")) else {
                    continue;
                };
                let continuing = if tp.contains_key("continuingSession") {
                    match c::to_int(&str_of(tp, "continuingSession")) {
                        Some(v) => v,
                        None => continue,
                    }
                } else {
                    1
                };
                let Some(end_node) = explicit_schedule_end(start_node, continuing) else {
                    continue;
                };
                let Some(raw_day) = c::to_int(&str_of(tp, "classDay")) else {
                    continue;
                };
                let day = raw_day + 1;
                if !(0..=6).contains(&raw_day) {
                    continue;
                }
                let (parity, cleaned) = extract_parity(&week_desc);
                for (sw, ew) in parse_weeks(&cleaned) {
                    // 单周(1)起点须奇/双周(2)起点须偶, 端点同 ZJU 修正。
                    let adjusted_start = match parity {
                        1 => {
                            if sw % 2 == 0 {
                                sw + 1
                            } else {
                                sw
                            }
                        }
                        2 => {
                            if sw % 2 != 0 {
                                sw + 1
                            } else {
                                sw
                            }
                        }
                        _ => sw,
                    };
                    if adjusted_start > ew {
                        continue;
                    }
                    let mut course = Course::new(
                        &name,
                        &room,
                        &teacher,
                        day,
                        start_node,
                        end_node,
                        adjusted_start,
                        ew,
                    );
                    course.course_type = parity;
                    out.push(course);
                }
            }
        }
    }
    out
}

/// dateList 中存在 selectCourseList 数组(:133-134/:142-143)。
fn has_anchor(source: &str) -> bool {
    parse_root(source)
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|root| root.get("dateList"))
        .and_then(Value::as_array)
        .map(|dl| {
            dl.iter().any(|g| {
                g.as_object()
                    .and_then(|o| o.get("selectCourseList"))
                    .map(Value::is_array)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// confidence(:129-136)。
pub fn confidence(source: &str) -> i32 {
    if c::is_blank(source) {
        return 0;
    }
    if has_anchor(source) {
        90
    } else {
        0
    }
}

/// matchedFeatures(:138-147)。
pub fn matched_features(source: &str) -> Vec<String> {
    if has_anchor(source) {
        vec!["selectCourseList".to_string()]
    } else {
        Vec::new()
    }
}
