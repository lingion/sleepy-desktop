//! JwSgAssetParser.kt(114 行, b356e2349)1:1 直译:
//! 拾光通用通路, 消费桥接 saveImportedCourses 提交的课程 JSON 数组
//! (字段合同 = vendor scripts/types/shiguang-bridge.d.ts, 拾光仓 MIT)。
//! 顶层对象仅接受 sleepySgAsset 标记信封的 coursesJson 原文; 否则按数组解析。
//! weeks 集合只压缩无缺口区间, 不补原文不存在的周次; 自定义时间保留 HH:mm,
//! 缺节次时用占位节次(customTime 默认 ps=1/pe=ps)。无效星期/节次/时间/空周次跳过。
//! org.json optInt 语义(Number 截断 / String 数值解析)与 calendar.rs 私有单点
//! 同构未公开, 本模块局部实现并记档。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;

use super::common as c;

fn opt_int(map: &Map<String, Value>, key: &str, default: i32) -> i32 {
    match map.get(key) {
        Some(Value::Number(n)) => n.as_f64().map(|d| d as i32).unwrap_or(default),
        Some(Value::String(s)) => string_to_int(s).unwrap_or(default),
        _ => default,
    }
}

/// org.json stringToInt: Integer.parseInt, 否则按 Java double 解析后截断。
fn string_to_int(text: &str) -> Option<i32> {
    let trimmed = c::trim(text);
    if let Some(v) = c::to_int(trimmed) {
        return Some(v);
    }
    let body = trimmed.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(trimmed);
    let (negative, unsigned) = match body.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, body.strip_prefix('+').unwrap_or(body)),
    };
    let value = match unsigned {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        _ => {
            if unsigned.is_empty()
                || !unsigned.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | 'e' | 'E' | '+' | '-'))
            {
                return None;
            }
            unsigned.parse::<f64>().ok()?
        }
    };
    Some((if negative { -value } else { value }) as i32)
}

fn opt_boolean(map: &Map<String, Value>, key: &str) -> bool {
    match map.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn weeks_of(map: &Map<String, Value>) -> Vec<i32> {
    let Some(items) = map.get("weeks").and_then(Value::as_array) else { return Vec::new() };
    let mut weeks: Vec<i32> = items.iter().filter_map(|w| opt_int_of(w, -1).filter(|v| *v > 0)).collect();
    weeks.sort_unstable();
    weeks.dedup();
    weeks
}

/// JSONArray.optInt(index, fallback): 同 optInt 语义(数组元素版)。
fn opt_int_of(value: &Value, fallback: i32) -> Option<i32> {
    match value {
        Value::Number(n) => n.as_f64().map(|d| d as i32).or(Some(fallback)),
        Value::String(s) => Some(string_to_int(s).unwrap_or(fallback)),
        _ => Some(fallback),
    }
}

pub fn generate(source: &str) -> Vec<Course> {
    let text = c::trim(source);
    let items: Vec<Value> = if text.starts_with('{') {
        let Some(root) = orgjson::strict_object(text) else { return Vec::new() };
        if !opt_boolean(&root, "sleepySgAsset") {
            return Vec::new();
        }
        // JSONObject.getString("coursesJson"): 缺失或非字符串 → JSONException → 空。
        let Some(raw) = root.get("coursesJson").and_then(Value::as_str) else { return Vec::new() };
        let Some(items) = orgjson::strict_array(raw) else { return Vec::new() };
        items
    } else {
        let Some(items) = orgjson::strict_array(text) else { return Vec::new() };
        items
    };

    let mut out = Vec::new();
    for item in &items {
        let Some(o) = item.as_object() else { continue };
        let name = c::trim(&c::opt_string(o, "name")).to_string();
        if name.is_empty() {
            continue;
        }
        let custom_time = opt_boolean(o, "isCustomTime");
        let (start_time, end_time) = if custom_time {
            (c::trim(&c::opt_string(o, "customStartTime")).to_string(), c::trim(&c::opt_string(o, "customEndTime")).to_string())
        } else {
            (String::new(), String::new())
        };
        if custom_time && !Course::is_valid_time_range(&start_time, &end_time) {
            continue;
        }
        let day = opt_int(o, "day", 0);
        let ps = opt_int(o, "startSection", if custom_time { 1 } else { 0 });
        let pe = opt_int(o, "endSection", if custom_time { ps } else { 0 });
        if !(1..=7).contains(&day) || ps <= 0 || pe <= 0 || pe < ps {
            continue;
        }
        let weeks = weeks_of(o);
        if weeks.is_empty() {
            continue;
        }
        let credit = match o.get("credit") {
            None | Some(Value::Null) => 0.0,
            Some(v) => {
                let raw = orgjson::value_to_string(v);
                c::to_float(&raw).filter(|f| f.is_finite()).unwrap_or(0.0)
            }
        };
        let teacher = c::trim(&c::opt_string(o, "teacher")).to_string();
        let room = c::trim(&c::opt_string(o, "position")).to_string();
        for mut course in to_courses(&name, &teacher, &room, day, ps, pe, &weeks) {
            course.start_time = start_time.clone();
            course.end_time = end_time.clone();
            course.credit = credit;
            out.push(course);
        }
    }
    out
}

fn to_courses(name: &str, teacher: &str, room: &str, day: i32, ps: i32, pe: i32, weeks: &[i32]) -> Vec<Course> {
    let start = weeks[0];
    let end = *weeks.last().unwrap();
    let span = end - start;
    if weeks.len() as i32 == span + 1 {
        return vec![course(name, teacher, room, day, ps, pe, start, end, 0)];
    }
    let half = if span >= 0 { span / 2 + 1 } else { 0 };
    if weeks.len() as i32 == half && weeks.iter().all(|w| w % 2 == 1) {
        return vec![course(name, teacher, room, day, ps, pe, start, end, 1)];
    }
    if weeks.len() as i32 == half && weeks.iter().all(|w| w % 2 == 0) {
        return vec![course(name, teacher, room, day, ps, pe, start, end, 2)];
    }
    contiguous_runs(weeks)
        .into_iter()
        .map(|(a, b)| course(name, teacher, room, day, ps, pe, a, b, 0))
        .collect()
}

fn contiguous_runs(weeks: &[i32]) -> Vec<(i32, i32)> {
    let mut runs = Vec::new();
    let mut run_start = weeks[0];
    let mut run_end = run_start;
    for w in &weeks[1..] {
        if *w == run_end + 1 {
            run_end = *w;
        } else {
            runs.push((run_start, run_end));
            run_start = *w;
            run_end = *w;
        }
    }
    runs.push((run_start, run_end));
    runs
}

fn course(name: &str, teacher: &str, room: &str, day: i32, ps: i32, pe: i32, a: i32, b: i32, ty: i32) -> Course {
    let mut course = Course::new(name, room, teacher, day, ps, pe, a, b);
    course.course_type = ty;
    course
}

/// confidence: 标记信封 或 trim 后以 "[" 开头且含 "day"/"weeks" 键文字 → 90, 否则 0。
pub fn confidence(source: &str) -> i32 {
    let marked = orgjson::strict_object(source).map(|root| opt_boolean(&root, "sleepySgAsset")).unwrap_or(false);
    if marked || (c::trim(source).starts_with('[') && source.contains("\"day\"") && source.contains("\"weeks\"")) {
        90
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) >= 80 {
        vec!["sg-asset-courses-json".to_string()]
    } else {
        Vec::new()
    }
}