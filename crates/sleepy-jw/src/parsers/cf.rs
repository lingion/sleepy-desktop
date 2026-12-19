//! JwChengFangParser.kt(131 行, b356e2349)1:1 直译:
//! 4 关键字 kcmc/xq/jcdm2/zcs 结构识别; 否则仅 kbxx 绑定 + 空数组的
//! 学期空信号; 节次去重排序连续块合并; zcs 逗号展开走
//! weekIntList2WeekBeanList 共享状态机(kingosoft.rs 单点)。
//! 上游 substringBefore(';') 偏离(括号配对提取)与 toIntOrNull 容差按基线保留。

use serde_json::Value;

use crate::course::Course;
use crate::script::json as script_json;

use super::common as c;
use super::kingosoft::week_int_list_to_week_bean_list;

const KEYS: [&str; 4] = ["kcmc", "xq", "jcdm2", "zcs"];

/// courseData(lazy): 4 关键字 → 任一行全有 4 键的数组; 否则 kbxx 空数组信号。
fn course_data(source: &str) -> Option<script_json::Literal> {
    if KEYS.iter().all(|k| source.contains(k)) {
        if let Some(literal) = script_json::find(source, |literal| {
            let Value::Array(arr) = &literal.value else {
                return false;
            };
            arr.iter().any(|item| {
                item.as_object()
                    .map(|row| KEYS.iter().all(|k| row.contains_key(*k)))
                    .unwrap_or(false)
            })
        }) {
            return Some(literal);
        }
    }
    if source.contains("kbxx") {
        return script_json::find(source, |literal| {
            let binding = literal.binding.as_deref().unwrap_or("");
            binding.rsplit('.').next().unwrap_or("") == "kbxx"
                && literal
                    .value
                    .as_array()
                    .map(|a| a.is_empty())
                    .unwrap_or(false)
        });
    }
    None
}

pub fn has_course_data(source: &str) -> bool {
    course_data(source).is_some()
}

pub fn extract_kbxx_json(source: &str) -> Option<String> {
    course_data(source).map(|literal| literal.json)
}

pub fn generate(source: &str) -> Vec<Course> {
    let Some(literal) = course_data(source) else {
        return Vec::new();
    };
    let Value::Array(arr) = &literal.value else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for item in arr {
        let Some(o) = item.as_object() else { continue };
        let name = c::trim(&c::opt_string(o, "kcmc")).to_string();
        if c::is_blank(&name) {
            continue;
        }
        let teacher = c::trim(&c::opt_string(o, "teaxms")).to_string();
        let room = c::trim(&c::opt_string(o, "jxcdmcs")).to_string();
        let Some(day) = c::to_int(c::trim(&c::opt_string(o, "xq"))) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        let jcdm2 = c::trim(&c::opt_string(o, "jcdm2")).to_string();
        if c::is_blank(&jcdm2) {
            continue;
        }
        let mut nodes = Vec::new();
        let mut bad_node = false;
        for token in jcdm2.split(',') {
            match c::to_int(c::trim(token)) {
                Some(v) if v > 0 => nodes.push(v),
                _ => {
                    bad_node = true;
                    break;
                }
            }
        }
        if bad_node {
            continue;
        }
        nodes.sort_unstable();
        nodes.dedup();
        let mut blocks: Vec<(i32, i32)> = Vec::new();
        for node in nodes {
            match blocks.last_mut() {
                Some(previous) if node == previous.1 + 1 => previous.1 = node,
                _ => blocks.push((node, node)),
            }
        }
        let zcs = c::trim(&c::opt_string(o, "zcs")).to_string();
        if c::is_blank(&zcs) {
            continue;
        }
        let mut week_list = Vec::new();
        let mut bad_week = false;
        for token in zcs.split(',') {
            match c::to_int(c::trim(token)) {
                Some(v) if v > 0 => week_list.push(v),
                _ => {
                    bad_week = true;
                    break;
                }
            }
        }
        if bad_week {
            continue;
        }
        for &(first, last) in &blocks {
            for (sw, ew, ty) in week_int_list_to_week_bean_list(&week_list) {
                let mut course = Course::new(&name, &room, &teacher, day, first, last, sw, ew);
                course.course_type = ty;
                result.push(course);
            }
        }
    }
    result
}

/// data 非空: 数组非空 = 100, 空数组 = 70; 无 data = 0。
pub fn confidence(source: &str) -> i32 {
    match course_data(source).and_then(|literal| literal.value.as_array().map(|a| a.len())) {
        Some(len) => {
            if len > 0 {
                100
            } else {
                70
            }
        }
        None => 0,
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    if has_course_data(source) {
        vec!["cf-course-schema".to_string()]
    } else {
        Vec::new()
    }
}
