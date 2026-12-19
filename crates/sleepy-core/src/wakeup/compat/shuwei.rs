//! WakeUpCompat.parseShuwei(:1124-1173)+ JwShuweiParser(:1390-1392)对位。
//! activities 数组含数组元素 → day×period 矩阵分支(数组位置权威);
//! 否则 activities/courseUnits/unitList 键定向 + 全键递归 visit。

use serde_json::Value;

use super::course::JwCourse;
use super::grammar::{java_parse_int, kotlin_trim};
use super::helpers::{
    distinct_courses, java_hash_order, kotlin_is_blank, parse_activity, parse_json_ordered,
};
use super::orgjson;

pub fn parse_shuwei(source: &str) -> Vec<JwCourse> {
    // substringAfter("index.js');", source): 无分隔符返回原串。
    let after = source
        .split_once("index.js');")
        .map(|(_, tail)| tail)
        .unwrap_or(source);
    let Some((root, order)) = parse_json_ordered(after) else {
        return Vec::new();
    };
    if let Value::Object(map) = &root {
        if let Some(slots) = orgjson::opt_array(map, "activities") {
            if slots.iter().any(|s| s.is_array()) {
                let units = if map.contains_key("unitCount") {
                    opt_int(map.get("unitCount"), 0)
                } else {
                    orgjson::opt_array(map, "courseUnits")
                        .map(|a| a.len() as i32)
                        .unwrap_or(12)
                };
                if units <= 0 {
                    return Vec::new();
                }
                let mut out = Vec::new();
                for (index, slot) in slots.iter().enumerate() {
                    let index = index as i32;
                    let day = index / units + 1;
                    if !(1..=7).contains(&day) {
                        continue;
                    }
                    let node = index % units + 1;
                    let Value::Array(items) = slot else { continue };
                    for item in items {
                        let Some(item_map) = item.as_object() else {
                            continue;
                        };
                        let name =
                            kotlin_trim(&orgjson::opt_string(item_map, "courseName")).to_string();
                        let bitmap =
                            kotlin_trim(&orgjson::opt_string(item_map, "vaildWeeks")).to_string();
                        if kotlin_is_blank(&name) || bitmap.chars().any(|c| c != '0' && c != '1') {
                            continue;
                        }
                        for (week, bit) in bitmap.chars().enumerate().skip(1) {
                            if bit == '1' {
                                out.push(JwCourse::new(
                                    &name,
                                    &orgjson::opt_string(item_map, "roomName"),
                                    &orgjson::opt_string(item_map, "teacherName"),
                                    day,
                                    node,
                                    node,
                                    week as i32,
                                    week as i32,
                                ));
                            }
                        }
                    }
                }
                return distinct_courses(out);
            }
        }
    }
    let mut result = Vec::new();
    fn visit(value: &Value, order: &orgjson::KeyOrder, result: &mut Vec<JwCourse>) {
        match value {
            Value::Array(items) => {
                let item_orders = order.array_items();
                for (i, item) in items.iter().enumerate() {
                    let child = item_orders.get(i).unwrap_or(&orgjson::KeyOrder::Leaf);
                    visit(item, child, result);
                }
            }
            Value::Object(map) => {
                for key in ["activities", "courseUnits", "unitList"] {
                    if let Some(array) = orgjson::opt_array(map, key) {
                        for row in array {
                            if let Value::Object(row_map) = row {
                                if let Some(courses) = parse_activity(row_map) {
                                    result.extend(courses);
                                }
                            }
                        }
                    }
                }
                // value.keys() = org.json HashMap 迭代序(桶序 + 桶内首插序)。
                let entries = order.object_entries();
                let inserted: Vec<String> = entries.iter().map(|(k, _)| k.clone()).collect();
                for key in java_hash_order(map, &inserted) {
                    if let Some(v) = map.get(key) {
                        let child = entries
                            .iter()
                            .find(|(k, _)| k == key)
                            .map(|(_, o)| o)
                            .unwrap_or(&orgjson::KeyOrder::Leaf);
                        visit(v, child, result);
                    }
                }
            }
            _ => {}
        }
    }
    visit(&root, &order, &mut result);
    distinct_courses(result)
}

/// JSONObject.optInt(key, fallback): Number 截断, 字符串 parseInt, 其余缺省。
fn opt_int(value: Option<&Value>, fallback: i32) -> i32 {
    match value {
        Some(Value::Number(n)) => n.as_f64().map(|f| f as i32).unwrap_or(fallback),
        Some(Value::String(s)) => java_parse_int(s).unwrap_or(fallback),
        _ => fallback,
    }
}

pub const MARKERS: [&str; 5] = [
    "courseUnits",
    "unitCount",
    "activities",
    "wut_table",
    "shuwei",
];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_shuwei(source);
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}
