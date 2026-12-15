//! JwFduParser.kt(144 行, b356e2349)直译: FDU 本科 print-data、研究生
//! results、旧 HTML 课程列表三面。接口事实 = DanXi-Dev/DanXi 3c1f5f0。
//! 只有本科星期日回退一周(JWGL 周日起周, 本模型周一起周); 研究生 ZCBH
//! 从第 1 周起位图, KSJCDM 是单节。JSON 解析走 kotlinx 严格语义
//! (serde_json 全消费, 与既有批同口径)。

use scraper::Html;
use serde_json::{Map, Value};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// JsonObject.text(:135-136): 字符串 primitive 才取, trim。
fn text(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key)
        .and_then(Value::as_str)
        .map(|s| c::trim(s).to_string())
}

/// JsonObject.optionalText(:138-139): 缺键/JsonNull → ""。
fn optional_text(map: &Map<String, Value>, key: &str) -> Option<String> {
    match map.get(key) {
        None | Some(Value::Null) => Some(String::new()),
        _ => text(map, key),
    }
}

/// JsonPrimitive.intOrNull 语义: content.toIntOrNull()。非字符串
/// primitive 的 content 对位: 数字走 serde 打印, true/false 字面量,
/// null → "null"(toIntOrNull 失败)。小数/溢出自然拒。
fn primitive_int(value: &Value) -> Option<i32> {
    match value {
        Value::Number(n) => c::to_int(&n.to_string()),
        Value::Bool(b) => c::to_int(if *b { "true" } else { "false" }),
        Value::Null => None,
        _ => None,
    }
}

/// JsonObject.integer(:141-142): 非字符串 primitive → intOrNull。
fn integer(map: &Map<String, Value>, key: &str) -> Option<i32> {
    match map.get(key)? {
        Value::String(_) => None,
        value => primitive_int(value),
    }
}

/// teachers(:144-149): null/JsonNull → ""; 非数组 → None; 每项必须
/// 字符串 primitive(trim), 过滤空串 join "/"。
fn teachers(value: Option<&Value>) -> Option<String> {
    match value {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::Array(items)) => {
            let mut names: Vec<String> = Vec::new();
            for item in items {
                let name = c::trim(item.as_str()?).to_string();
                if !name.is_empty() {
                    names.push(name);
                }
            }
            Some(names.join("/"))
        }
        _ => None,
    }
}

/// undergraduateActivities(:22-28): root 无 "results" 键时
/// studentTableVms[0].activities。
fn undergraduate_activities(root: &Map<String, Value>) -> Option<&Vec<Value>> {
    if root.contains_key("results") {
        return None;
    }
    let tables = root.get("studentTableVms")?.as_array()?;
    let first = tables.first()?.as_object()?;
    first.get("activities")?.as_array()
}

/// postgraduateResults(:29-35): root 无 "studentTableVms" 键时 results
/// 数组且某行含 KCMC/ZCBH/XQ/KSJCDM 全键。
fn postgraduate_results(root: &Map<String, Value>) -> Option<&Vec<Value>> {
    if root.contains_key("studentTableVms") {
        return None;
    }
    let rows = root.get("results")?.as_array()?;
    let complete = rows.iter().any(|row| {
        row.as_object()
            .map(|o| {
                ["KCMC", "ZCBH", "XQ", "KSJCDM"]
                    .iter()
                    .all(|k| o.contains_key(*k))
            })
            .unwrap_or(false)
    });
    complete.then_some(rows)
}

/// isJsonSource(:19-21): 可解析或 trimStart 首字符 ∈ {,[,"。
fn is_json_source(source: &str, parsed: &Option<Value>) -> bool {
    if parsed.is_some() {
        return true;
    }
    matches!(source.trim_start().chars().next(), Some('{' | '[' | '"'))
}

/// parseUndergraduate(:44-64)。
fn parse_undergraduate(activities: &[Value]) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for element in activities {
        let Some(activity) = element.as_object() else {
            continue;
        };
        let Some(name) = text(activity, "courseName").filter(|n| !n.is_empty()) else {
            continue;
        };
        let Some(day) = integer(activity, "weekday").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(first) = integer(activity, "startUnit") else {
            continue;
        };
        let Some(last) = integer(activity, "endUnit") else {
            continue;
        };
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
            || !(first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last)
        {
            continue;
        }
        let Some(raw_weeks) = activity.get("weekIndexes").and_then(Value::as_array) else {
            continue;
        };
        let mut weeks: Vec<i32> = Vec::new();
        let mut invalid = false;
        for value in raw_weeks {
            let week = match value {
                Value::String(_) => None,
                other => primitive_int(other),
            };
            let Some(week) = week.filter(|w| (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(w))
            else {
                invalid = true;
                break;
            };
            weeks.push(if day == 7 { week - 1 } else { week });
        }
        if invalid {
            continue;
        }
        weeks.retain(|w| *w >= 1);
        weeks.sort_unstable();
        weeks.dedup();
        let Some(teacher) = teachers(activity.get("teachers")) else {
            continue;
        };
        let Some(room) = optional_text(activity, "room") else {
            continue;
        };
        // 钉住的课表源不establish学分/备注字段(:60 注释)。
        for week in weeks {
            let course = Course::new(&name, &room, &teacher, day, first, last, week, week);
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// parsePostgraduate(:66-83)。
fn parse_postgraduate(results: &[Value]) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for element in results {
        let Some(row) = element.as_object() else {
            continue;
        };
        let Some(name) = text(row, "KCMC").filter(|n| !n.is_empty()) else {
            continue;
        };
        let Some(day) = integer(row, "XQ").filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(node) =
            integer(row, "KSJCDM").filter(|n| (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(n))
        else {
            continue;
        };
        let Some(bitmap) = row.get("ZCBH").and_then(Value::as_str) else {
            continue;
        };
        let units: Vec<char> = bitmap.chars().collect();
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND as usize).contains(&units.len())
            || units.iter().any(|ch| *ch != '0' && *ch != '1')
        {
            continue;
        }
        let Some(teacher) = optional_text(row, "JSXM") else {
            continue;
        };
        let Some(room) = optional_text(row, "JASMC") else {
            continue;
        };
        for (index, bit) in units.iter().enumerate() {
            if *bit != '1' {
                continue;
            }
            let week = index as i32 + 1;
            let course = Course::new(&name, &room, &teacher, day, node, node, week, week);
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// parseHtml(:85-110)。
fn parse_html(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in ch::select(&doc, "table.table.table-hover") {
        let mut name = String::new();
        let Some(body) = c::element_select_first(table, "tbody") else {
            continue;
        };
        for row in ch::children_tagged(body, &["tr"]) {
            let cells = ch::children_tagged(row, &["td"]);
            match cells.len() {
                6 => name = c::trim(&ch::text(cells[1])).to_string(),
                4 => {}
                _ => {
                    name = String::new();
                    continue;
                }
            }
            if name.is_empty() {
                continue;
            }
            let fields = &cells[cells.len() - 4..];
            let timing_text = ch::text(fields[1]);
            let Some(timing) = c::match_entire(
                r"星期\s*([一二三四五六日天])\s*[：:]?\s*第\s*([0-9,，\s-]+)\s*节",
                c::trim(&timing_text),
            ) else {
                continue;
            };
            let day = match timing[1].as_str() {
                "一" => 1,
                "二" => 2,
                "三" => 3,
                "四" => 4,
                "五" => 5,
                "六" => 6,
                _ => 7,
            };
            let room = c::trim(&ch::text(fields[0])).to_string();
            let weeks = school_week_ranges(&ch::text(fields[2]), false);
            for (first, last) in school_node_ranges(&timing[2]) {
                for (from, to, parity) in &weeks {
                    let mut course = Course::new(&name, &room, "", day, first, last, *from, *to);
                    course.course_type = *parity;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// generateCourseList(:37-43)。
pub fn generate(source: &str) -> Vec<Course> {
    let parsed = serde_json::from_str::<Value>(source).ok();
    if is_json_source(source, &parsed) {
        if let Some(root) = parsed.as_ref().and_then(Value::as_object) {
            if let Some(activities) = undergraduate_activities(root) {
                return parse_undergraduate(activities);
            }
            if let Some(results) = postgraduate_results(root) {
                return parse_postgraduate(results);
            }
        }
        return Vec::new();
    }
    parse_html(source)
}

/// confidence(:112-116)。
pub fn confidence(source: &str) -> i32 {
    let parsed = serde_json::from_str::<Value>(source).ok();
    if let Some(root) = parsed.as_ref().and_then(Value::as_object) {
        if undergraduate_activities(root).is_some() || postgraduate_results(root).is_some() {
            return 100;
        }
    }
    if !is_json_source(source, &parsed) {
        let doc = Html::parse_document(source);
        if !ch::select(&doc, "table.table.table-hover").is_empty() {
            return 100;
        }
    }
    0
}

/// matchedFeatures(:118-123)。
pub fn matched_features(source: &str) -> Vec<String> {
    let parsed = serde_json::from_str::<Value>(source).ok();
    if let Some(root) = parsed.as_ref().and_then(Value::as_object) {
        if undergraduate_activities(root).is_some() {
            return vec!["fdu-undergraduate-print-data".to_string()];
        }
        if postgraduate_results(root).is_some() {
            return vec!["fdu-postgraduate-results".to_string()];
        }
    }
    if !is_json_source(source, &parsed) {
        let doc = Html::parse_document(source);
        if !ch::select(&doc, "table.table.table-hover").is_empty() {
            return vec!["declared-fdu-list".to_string()];
        }
    }
    Vec::new()
}
