//! JwZjuParser.kt(117 行, b356e2349)直译: 浙大正方新版 UGR 本研课表
//! kbList JSON。kcb 是 "课名<br>周次串<br>老师<br>教室" HTML 片段,
//! zwf 截断 + br 分段; dsz "0"单/"1"双/其余每周; skcd 缺省 1 显式非法拒行。
//! explicitScheduleEnd/adjustedRange 单点消费。
//! 上游协议形态参考 Xecades/zju-ical-py (LGPL-2.1), 仅字段映射。

use serde_json::Value;

use crate::bounds::explicit_schedule_end;
use crate::course::Course;
use crate::parity::adjusted_range;

use super::common as c;

/// kotlinx Json { isLenient } total 化入口(qz_app 同款记档)。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(source).ok()
}

/// JsonObject.str(:116-117): JsonPrimitive.contentOrNull trim。
fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    let content = match map.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    };
    content.map(|s| c::trim(&s).to_string()).unwrap_or_default()
}

/// parseWeekSegments(:80-96): 剥 周/(单)/(双) 后逗号分段, 端点已定型不动调整。
fn parse_week_segments(s: &str) -> Vec<(i32, i32)> {
    if c::is_blank(s) {
        return Vec::new();
    }
    let replaced = s.replace('周', "").replace("(单)", "").replace("(双)", "");
    let clean = c::trim(&replaced);
    let mut out = Vec::new();
    for seg in clean
        .split([',', '，'])
        .map(c::trim)
        .filter(|s| !s.is_empty())
    {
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

/// generateCourseList(:27-69)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(kb_list) = root.get("kbList").and_then(Value::as_array) else {
        return Vec::new();
    };
    let br = c::java_regex(r"(?i)<br\s*/?>");
    let mut out: Vec<Course> = Vec::new();
    for el in kb_list {
        let Some(obj) = el.as_object() else { continue };
        let Some(xqj) = c::to_int(&str_of(obj, "xqj")) else {
            continue;
        };
        let type_int = match str_of(obj, "dsz").as_str() {
            "0" => 1,
            "1" => 2,
            _ => 0,
        };
        let Some(djj) = c::to_int(&str_of(obj, "djj")) else {
            continue;
        };
        let skcd = if obj.contains_key("skcd") {
            match c::to_int(&str_of(obj, "skcd")) {
                Some(v) => v,
                None => continue,
            }
        } else {
            1
        };
        let Some(end_node) = explicit_schedule_end(djj, skcd) else {
            continue;
        };
        if !(1..=7).contains(&xqj) {
            continue;
        }
        let raw_kcb = str_of(obj, "kcb");
        let head = raw_kcb.splitn(2, "zwf").next().unwrap_or("");
        let kcb: Vec<String> = br
            .split(head)
            .filter_map(Result::ok)
            .map(|s| s.to_string())
            .collect();
        if kcb.is_empty() {
            continue;
        }
        let Some(first) = kcb.first() else { continue };
        let name = c::trim(&first.replace('(', "（").replace(')', "）")).to_string();
        let time_string = c::trim(kcb.get(1).map(String::as_str).unwrap_or("")).to_string();
        let teacher = c::trim(kcb.get(2).map(String::as_str).unwrap_or("")).to_string();
        let location = c::trim(kcb.get(3).map(String::as_str).unwrap_or("")).to_string();
        for (start_w, end_w) in parse_week_segments(&time_string) {
            let (sw, ew) = adjusted_range(start_w, end_w, type_int);
            let mut course = Course::new(&name, &location, &teacher, xqj, djj, end_node, sw, ew);
            course.course_type = type_int;
            out.push(course);
        }
    }
    out
}

/// confidence(:98-104): 源非 blank 且 kbList 为数组 90。
pub fn confidence(source: &str) -> i32 {
    if c::is_blank(source) {
        return 0;
    }
    parse_root(source)
        .as_ref()
        .and_then(Value::as_object)
        .map(|root| {
            if root.get("kbList").map(Value::is_array).unwrap_or(false) {
                90
            } else {
                0
            }
        })
        .unwrap_or(0)
}

/// matchedFeatures(:106-113)。
pub fn matched_features(source: &str) -> Vec<String> {
    let hit = parse_root(source)
        .as_ref()
        .and_then(Value::as_object)
        .map(|root| root.get("kbList").map(Value::is_array).unwrap_or(false))
        .unwrap_or(false);
    if hit {
        vec!["kbList".to_string()]
    } else {
        Vec::new()
    }
}
