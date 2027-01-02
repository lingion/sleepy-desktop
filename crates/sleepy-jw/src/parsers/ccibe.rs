//! JwCcibeParser.kt(48 行, b356e2349)直译: ResponseData 显式周界,
//! 逐周信封 requestWeek 覆盖行界; 信封完整性校验失败整批 Err
//! (error → IllegalStateException, require → IllegalArgumentException,
//! getJSONObject → JSONException; 消息前 60 字, registry 直透)。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;
use crate::week_ranges::school_node_ranges;

use super::common as c;

/// registry 异常字段口径: "${simpleName}: ${message.take(60)}"。
fn err(class: &str, message: &str) -> String {
    let brief: String = message.chars().take(60).collect();
    format!("{class}: {brief}")
}

/// (row.opt(key) as? String)?.trim().orEmpty()。
fn string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => c::trim(s).to_string(),
        _ => String::new(),
    }
}

/// row.opt(key)?.toString()?.toIntOrNull()(NULL/缺键 → None)。
fn number(map: &Map<String, Value>, key: &str) -> Option<i32> {
    let raw = orgjson::value_to_string(map.get(key)?);
    c::to_int(&raw)
}

/// pages 的一页: (行数组, 周次); 无 weeks 键时只有一页, 周次为 None。
type Page = (Vec<Value>, Option<i32>);

/// pages(:27-44): 无 weeks 键 → 单页 wdkb; 有 → 逐周信封全量校验。
fn pages(root: &Map<String, Value>) -> Result<Vec<Page>, String> {
    if !root.contains_key("weeks") {
        return Ok(match c::opt_array(root, "wdkb") {
            Some(rows) => vec![(rows.clone(), None)],
            None => Vec::new(),
        });
    }
    let calendar = c::opt_object(root, "calendar")
        .ok_or_else(|| err("IllegalStateException", "缺少学期日历"))?;
    let count = number(calendar, "allWeek")
        .filter(|v| (1..=366).contains(v))
        .ok_or_else(|| err("IllegalStateException", "缺少有效的学期周数"))?;
    let id = match calendar.get("id") {
        Some(Value::String(s)) if !c::is_blank(s) => s.clone(),
        _ => return Err(err("IllegalStateException", "缺少学期标识")),
    };
    let pages = c::opt_array(root, "weeks")
        .ok_or_else(|| err("IllegalStateException", "逐周课表格式不正确"))?;
    if pages.len() as i32 != count {
        return Err(err("IllegalArgumentException", "逐周课表不完整"));
    }
    let mut seen: Vec<i32> = Vec::new();
    let mut out: Vec<Page> = Vec::new();
    for page in pages {
        let page = page
            .as_object()
            .ok_or_else(|| err("JSONException", "JSONObject[\"week\"] not found."))?;
        let week = number(page, "week")
            .filter(|w| (1..=count).contains(w))
            .ok_or_else(|| err("IllegalStateException", "课表周次无效"))?;
        if seen.contains(&week) {
            return Err(err("IllegalArgumentException", "逐周课表包含重复周次"));
        }
        seen.push(week);
        let data = c::opt_object(page, "data")
            .ok_or_else(|| err("IllegalStateException", "缺少逐周课表数据"))?;
        if let Some(inner) = c::opt_object(data, "calendar") {
            if c::opt_string(inner, "id") != id {
                return Err(err("IllegalArgumentException", "逐周课表学期不一致"));
            }
        }
        let rows = c::opt_array(data, "wdkb")
            .ok_or_else(|| err("IllegalStateException", "缺少课程数组"))?;
        out.push((rows.clone(), Some(week)));
    }
    Ok(out)
}

/// generateCourseList(:8-25) total 化: 基线异常经 Err 透出。
pub fn generate_result(source: &str) -> Result<Vec<Course>, String> {
    let root = orgjson::strict_object(source)
        .ok_or_else(|| err("JSONException", "A JSONObject text must begin with '{'"))?;
    let mut out: Vec<Course> = Vec::new();
    for (rows, request_week) in pages(&root)? {
        for row in &rows {
            let Some(row) = row.as_object() else { continue };
            let name = string(row, "kcmc");
            if name.is_empty() {
                continue;
            }
            let xqj_raw = c::opt_string(row, "xqj");
            let xqj = c::trim(&xqj_raw).replace(['七', '天'], "日");
            // Kotlin String.indexOf(String): UTF-16 索引; 全 BMP 汉字按 char 计同值。
            let day = "一二三四五六日"
                .find(&xqj)
                .map(|off| "一二三四五六日"[..off].chars().count() as i32 + 1)
                .unwrap_or(0);
            if !(1..=7).contains(&day) || c::trim(&xqj_raw).encode_utf16().count() != 1 {
                continue;
            }
            let from = match request_week {
                Some(w) => w,
                None => match number(row, "qsz").filter(|v| (1..=366).contains(v)) {
                    Some(v) => v,
                    None => continue,
                },
            };
            let to = match request_week {
                Some(w) => w,
                None => match number(row, "jsz").filter(|v| (from..=366).contains(v)) {
                    Some(v) => v,
                    None => continue,
                },
            };
            let room = string(row, "jxdd");
            let teacher = string(row, "jsxm");
            for (first, last) in school_node_ranges(&c::opt_string(row, "jc")) {
                let course = Course::new(&name, &room, &teacher, day, first, last, from, to);
                if !out.contains(&course) {
                    out.push(course);
                }
            }
        }
    }
    Ok(out)
}

/// generateCourseList 的 total 入口(registry 之外的消费点用)。
pub fn generate(source: &str) -> Vec<Course> {
    generate_result(source).unwrap_or_default()
}

/// confidence(:46)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"wdkb\"") && source.contains("\"calendar\"") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:47)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["CCIBE/calendar/wdkb".to_string()]
    } else {
        Vec::new()
    }
}
