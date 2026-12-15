//! JwNewUrpParser.kt(200 行) + JwNewUrpSuperParser.kt(189 行) 直译, b356e2349。
//! 嵌套变体: dateList[].selectCourseList[].timeAndPlaceList[], 失败回退 Super;
//! 二维数组变体: kcm/jsm/jxlm/jasm/cxjc + id{s kxq,skjc,skzc}, 位图仅 0/1 且长度 <=366。
//! SHOU 别名: 顶层 courseName 为空时逐 arrangement 读 coureName(不跨兄弟泄漏)。

use serde_json::{Map, Value};

use crate::bounds::{explicit_schedule_end, EXPLICIT_SCHEDULE_RESOURCE_BOUND as BOUND};
use crate::course::Course;
use crate::orgjson;
use crate::script::json as script_json;

use super::common as c;

// ─── JwNewUrpParser ─────────────────────────────────────

pub fn generate(source: &str) -> Vec<Course> {
    let Some(literal) = script_json::find(source, |literal| {
        let Some(obj) = literal.value.as_object() else {
            return false;
        };
        let Some(dates) = obj.get("dateList").and_then(Value::as_array) else {
            return false;
        };
        dates.is_empty()
            || dates.iter().any(|group| {
                group
                    .as_object()
                    .and_then(|o| o.get("selectCourseList"))
                    .map(Value::is_array)
                    .unwrap_or(false)
            })
    }) else {
        return super_generate(source);
    };
    let Some(root) = orgjson::strict_object(&literal.json) else {
        return super_generate(source);
    };
    let Some(date_list) = root.get("dateList").and_then(Value::as_array) else {
        return super_generate(source);
    };
    if date_list.is_empty() {
        return Vec::new();
    }
    let mut course_list: Vec<&Map<String, Value>> = Vec::new();
    for group in date_list {
        let Some(o) = group.as_object() else { continue };
        let Some(sc) = o.get("selectCourseList").and_then(Value::as_array) else {
            continue;
        };
        for item in sc {
            if let Some(map) = item.as_object() {
                course_list.push(map);
            }
        }
    }
    let mut result = Vec::new();
    for course in course_list {
        let course_name = c::trim(&c::opt_string(course, "courseName")).to_string();
        let teacher = c::trim(&c::opt_string(course, "attendClassTeacher")).to_string();
        let Some(list) = course.get("timeAndPlaceList").and_then(Value::as_array) else {
            continue;
        };
        for item in list {
            let Some(tp) = item.as_object() else { continue };
            let name = if course_name.is_empty() {
                c::trim(&c::opt_string(tp, "coureName")).to_string()
            } else {
                course_name.clone()
            };
            if name.is_empty() {
                continue;
            }
            let Some(day) = c::to_int(&c::opt_string(tp, "classDay")) else {
                continue;
            };
            let Some(start_node) = c::to_int(&c::opt_string(tp, "classSessions")) else {
                continue;
            };
            let Some(continuing) = c::to_int(&c::opt_string(tp, "continuingSession")) else {
                continue;
            };
            if !(1..=7).contains(&day) {
                continue;
            }
            let Some(end_node) = explicit_schedule_end(start_node, continuing) else {
                continue;
            };
            let class_week = c::opt_string(tp, "classWeek");
            let campus = c::opt_string(tp, "campusName");
            let building = c::opt_string(tp, "teachingBuildingName");
            let room = c::opt_string(tp, "classroomName");
            let full_room = c::trim(&format!("{campus}{building}{room}")).to_string();
            let week_bits = parse_week_bits(&class_week);
            if week_bits.is_empty() {
                continue;
            }
            for (first, last, ty) in week_bits_to_ranges(&week_bits) {
                let mut out = Course::new(
                    &name, &full_room, &teacher, day, start_node, end_node, first, last,
                );
                out.course_type = ty;
                result.push(out);
            }
        }
    }
    result
}

/// T8: dateList+selectCourseList+timeAndPlaceList = 100; 两件 = 80; 仅 dateList = 50。
pub fn confidence(source: &str) -> i32 {
    let has_date = source.contains("dateList");
    let has_select = source.contains("selectCourseList");
    let has_time = source.contains("timeAndPlaceList");
    if has_date && has_select && has_time {
        100
    } else if has_date && has_select {
        80
    } else if has_date {
        50
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for key in [
        "dateList",
        "selectCourseList",
        "timeAndPlaceList",
        "classWeek",
    ] {
        if source.contains(key) {
            out.push(key.to_string());
        }
    }
    out
}

// ─── JwNewUrpSuperParser ────────────────────────────────

pub fn super_generate(source: &str) -> Vec<Course> {
    let Some(literal) = script_json::find(source, |literal| {
        let Value::Array(arr) = &literal.value else {
            return false;
        };
        course_rows(arr).iter().any(|row| {
            row.contains_key("kcm")
                && row
                    .get("id")
                    .map(|v| {
                        v.as_object()
                            .map(|o| o.contains_key("skzc"))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false)
        })
    }) else {
        return Vec::new();
    };
    let Some(arr) = orgjson::strict_array(&literal.json) else {
        return Vec::new();
    };
    if arr.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for item in course_rows(&arr) {
        let name = c::trim(&c::opt_string(item, "kcm")).to_string();
        if c::is_blank(&name) {
            continue;
        }
        let teacher = c::trim(&c::opt_string(item, "jsm")).to_string();
        let building = c::trim(&c::opt_string(item, "jxlm")).to_string();
        let room = c::trim(&c::opt_string(item, "jasm")).to_string();
        let full_room = format!("{building}{room}");
        let full_room = c::trim(&full_room).to_string();
        let Some(id) = item.get("id").and_then(Value::as_object) else {
            continue;
        };
        let Some(day) = c::to_int(&c::opt_string(id, "skxq")) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        let Some(start_node) = c::to_int(&c::opt_string(id, "skjc")) else {
            continue;
        };
        let Some(continuing) = c::to_int(&c::opt_string(item, "cxjc")) else {
            continue;
        };
        let Some(real_end_node) = explicit_schedule_end(start_node, continuing) else {
            continue;
        };
        let skzc = c::opt_string(id, "skzc");
        if c::is_blank(&skzc) {
            continue;
        }
        let week_bits = parse_week_bits(&skzc);
        if week_bits.is_empty() {
            continue;
        }
        for (first, last, ty) in week_bits_to_ranges(&week_bits) {
            let mut out = Course::new(
                &name,
                &full_room,
                &teacher,
                day,
                start_node,
                real_end_node,
                first,
                last,
            );
            out.course_type = ty;
            result.push(out);
        }
    }
    result
}

/// 一维/二维数组扁平化为一维对象列表(内层组按文档序)。
fn course_rows(arr: &[Value]) -> Vec<&Map<String, Value>> {
    let mut out = Vec::new();
    for item in arr {
        match item {
            Value::Object(map) => out.push(map),
            Value::Array(inner) => {
                for sub in inner {
                    if let Some(map) = sub.as_object() {
                        out.push(map);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// 位图: 空/长度>366/非 0-1 → 空; '1' 的位置 i+1。
fn parse_week_bits(s: &str) -> Vec<i32> {
    if s.is_empty()
        || s.chars().count() > BOUND as usize
        || s.chars().any(|ch| ch != '0' && ch != '1')
    {
        return Vec::new();
    }
    s.char_indices()
        .filter(|(_, ch)| *ch == '1')
        .map(|(i, _)| s[..i].chars().count() as i32 + 1)
        .collect()
}

/// 位图归并: gap1 连续段 type=0; gap2 连续段按起点奇偶 type=1/2; 其他单点 type=0。
/// JwNewUrpParser 与 JwNewUrpSuperParser 两处同名函数语义一致, 单点实现。
fn week_bits_to_ranges(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    if weeks.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut i = 0usize;
    while i < weeks.len() {
        let start = weeks[i];
        let mut end = start;
        if i + 1 < weeks.len() {
            let gap = weeks[i + 1] - start;
            match gap {
                1 => {
                    let mut k = i + 1;
                    end = weeks[k];
                    while k + 1 < weeks.len() && weeks[k + 1] - weeks[k] == 1 {
                        k += 1;
                        end = weeks[k];
                    }
                    result.push((start, end, 0));
                    i = k + 1;
                }
                2 => {
                    let mut k = i + 1;
                    end = weeks[k];
                    while k + 1 < weeks.len() && weeks[k + 1] - weeks[k] == 2 {
                        k += 1;
                        end = weeks[k];
                    }
                    let ty = if start % 2 != 0 { 1 } else { 2 };
                    result.push((start, end, ty));
                    i = k + 1;
                }
                _ => {
                    result.push((start, end, 0));
                    i += 1;
                }
            }
        } else {
            result.push((start, end, 0));
            i += 1;
        }
    }
    result
}

/// 二维数组结构识别(hasFlatArraySchema): 锚点 = kcm + id.skzc。
pub fn has_flat_array_schema(source: &str) -> bool {
    script_json::find(source, |literal| {
        let Value::Array(arr) = &literal.value else {
            return false;
        };
        course_rows(arr).iter().any(|row| {
            row.contains_key("kcm")
                && row
                    .get("id")
                    .map(|v| {
                        v.as_object()
                            .map(|o| o.contains_key("skzc"))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false)
        })
    })
    .is_some()
}

/// 置信度: skzc+id+kcm=100; skzc+id=70; skzc=30。
pub fn confidence_super(source: &str) -> i32 {
    let has_skzc = source.contains("\"skzc\"");
    let has_id = source.contains("\"id\"");
    let has_kcm = source.contains("\"kcm\"");
    if has_skzc && has_id && has_kcm {
        100
    } else if has_skzc && has_id {
        70
    } else if has_skzc {
        30
    } else {
        0
    }
}

pub fn features_super(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["skzc", "id", "kcm", "jxlm", "cxjc"] {
        if source.contains(&format!("\"{key}\"")) {
            out.push(key.to_string());
        }
    }
    out
}
