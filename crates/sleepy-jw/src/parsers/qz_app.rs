//! JwQzAppParser.kt(217 行, b356e2349)直译: 强智移动教务 SPA 课表 JSON
//! (type=qz_app)。source 是 JSON 响应体或 {"weeks":[<单次响应>,…]} 合并源;
//! 完全相同的行只展开一次(kotlinx JsonObject.toString() 去重键)。
//!
//! 记档偏差: serde_json 默认 BTreeMap 键序对相同行去重结果无影响; 解析失败
//! total 化为 Err, registry 映射 attempt.exception(基线 SerializationException)。

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::course::Course;

use super::common as c;

/// kotlinx Json { ignoreUnknownKeys = true; isLenient = true } 的 total 化入口:
/// serde_json 对合法 JSON 子集同语义; 非法输入返回 Err(基线抛 SerializationException)。
pub fn generate(source: &str) -> Result<Vec<Course>, String> {
    let root: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
    Ok(generate_value(&root))
}

/// 解析成功路径(空数组/401/data 非数组 → 空)。
fn generate_value(root: &Value) -> Vec<Course> {
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let grids = extract_grids(root);
    let mut seen: HashSet<String> = HashSet::new();
    let mut result: Vec<Course> = Vec::new();
    for grid in grids {
        let Some(rows) = grid.get("courses").and_then(Value::as_array) else {
            continue;
        };
        for el in rows {
            let Some(o) = el.as_object() else { continue };
            // kotlinx JsonObject.toString(): 紧凑序列化(键序差异只影响键本身,
            // 相同行始终映射同一键, 不同行不会因键序归并)。
            let dedup_key = el.to_string();
            if !seen.insert(dedup_key) {
                continue;
            }
            let str_of = |k: &str| -> String {
                match o.get(k) {
                    Some(Value::String(s)) => c::trim(s).to_string(),
                    Some(Value::Number(n)) => c::trim(&n.to_string()).to_string(),
                    Some(Value::Bool(b)) => b.to_string(),
                    _ => String::new(),
                }
            };
            let name = str_of("courseName");
            if c::is_blank(&name) {
                continue;
            }
            let teacher = str_of("teacherName");
            let room = [
                str_of("classroomNub"),
                str_of("classroomName"),
                str_of("location"),
            ]
            .into_iter()
            .find(|s| !c::is_blank(s))
            .unwrap_or_default();
            let time_specs = parse_class_time(&str_of("classTime"));
            if time_specs.is_empty() {
                continue;
            }
            let class_week = str_of("classWeek");
            let spec = if c::is_blank(&class_week) {
                str_of("classWeekDetails")
            } else {
                class_week
            };
            let weeks = parse_week_spec(&spec);
            for (day, start_node, end_node) in time_specs {
                for (sw, ew, ty) in week_runs(&weeks) {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, start_node, end_node, sw, ew);
                    course.course_type = ty;
                    result.push(course);
                }
            }
        }
    }
    result
}

/// extractGrids: {"weeks":[…]} → 各元素 data 数组的对象; 否则 root data 数组对象。
fn extract_grids(root: &Map<String, Value>) -> Vec<&Map<String, Value>> {
    if let Some(weeks) = root.get("weeks").and_then(Value::as_array) {
        return weeks
            .iter()
            .filter_map(Value::as_object)
            .filter_map(|w| w.get("data").and_then(Value::as_array))
            .flat_map(|data| data.iter().filter_map(Value::as_object))
            .collect();
    }
    match root.get("data").and_then(Value::as_array) {
        Some(data) => data.iter().filter_map(Value::as_object).collect(),
        None => Vec::new(),
    }
}

/// classTime 编码 → [(day, start, end)]: 首位 = 星期(1-7), 其余每 2 位一对;
/// 每 4 位 = (start, end) 各 2 位, 剩 2 位 = 单节。非法整体空。
pub fn parse_class_time(v: &str) -> Vec<(i32, i32, i32)> {
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
        return Vec::new();
    }
    let day = (v.as_bytes()[0] - b'0') as i32;
    if !(1..=7).contains(&day) {
        return Vec::new();
    }
    let rest = &v[1..];
    if !rest.len().is_multiple_of(2) || rest.is_empty() {
        return Vec::new();
    }
    let mut specs = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let Some(start) = c::to_int(&rest[i..i + 2]) else {
            return Vec::new();
        };
        let end = if i + 4 <= rest.len() {
            let Some(end) = c::to_int(&rest[i + 2..i + 4]) else {
                return Vec::new();
            };
            end
        } else {
            start
        };
        if start < 1 || end < start {
            return Vec::new();
        }
        specs.push((day, start, end));
        i += 4;
    }
    specs
}

/// 周次集合 "1-4,6-19" → 排序去重周次列表; 域外/非法 token 忽略。
pub fn parse_week_spec(spec: &str) -> Vec<i32> {
    let mut weeks = std::collections::BTreeSet::new();
    for token in spec.split(',') {
        let t = c::trim(token);
        if t.is_empty() {
            continue;
        }
        if let Some(range) = c::match_entire(r"(\d+)-(\d+)", t) {
            let Some(lo) = c::to_int(&range[1]) else {
                continue;
            };
            let Some(hi) = c::to_int(&range[2]) else {
                continue;
            };
            if (1..=30).contains(&lo) && (lo..=30).contains(&hi) {
                for w in lo..=hi {
                    weeks.insert(w);
                }
            }
        } else {
            let Some(one) = c::match_entire(r"(\d+)", t) else {
                continue;
            };
            let Some(one) = c::to_int(&one[1]) else {
                continue;
            };
            if (1..=30).contains(&one) {
                weeks.insert(one);
            }
        }
    }
    weeks.into_iter().collect()
}

/// 周次列表 → 连续段: 单连续段 type=0; 整体等差 step=2 → 单/双周; 多段逐段 type=0。
pub fn week_runs(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    if weeks.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<(i32, i32)> = Vec::new();
    let mut start = weeks[0];
    let mut prev = weeks[0];
    for w in &weeks[1..] {
        if *w == prev + 1 {
            prev = *w;
        } else {
            runs.push((start, prev));
            start = *w;
            prev = *w;
        }
    }
    runs.push((start, prev));
    if runs.len() == 1 {
        return vec![(runs[0].0, runs[0].1, 0)];
    }
    if weeks.len() >= 2 && (1..weeks.len()).all(|i| weeks[i] - weeks[i - 1] == 2) {
        let ty = if weeks[0] % 2 == 1 { 1 } else { 2 };
        return vec![(weeks[0], weeks[weeks.len() - 1], ty)];
    }
    runs.into_iter().map(|(a, b)| (a, b, 0)).collect()
}

pub fn confidence(source: &str) -> i32 {
    if source.contains("\"classWeekDetails\"") && source.contains("\"classTime\"") {
        90
    } else if source.contains("\"classWeek\"") && source.contains("\"classTime\"") {
        85
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut features = Vec::new();
    if source.contains("\"classWeekDetails\"") {
        features.push("classWeekDetails".to_string());
    }
    if source.contains("\"classTime\"") {
        features.push("classTime".to_string());
    }
    if source.contains("\"courses\":[") {
        features.push("courses[]".to_string());
    }
    if source.contains("\"code\"") && source.contains("\"Msg\"") {
        features.push("code/Msg envelope".to_string());
    }
    features
}
