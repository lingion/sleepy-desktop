//! JwWiseduParser.kt(142 行, b356e2349)直译: 金智 jwapp 课表 JSON。
//! datas.<module>.rows 行粒度; SKZC bitmap 下标 i=第 i+1 周; weekRuns
//! 口径与 chaoxing::week_runs 相同(单点复用, 报告记档)。子类 WHUT 注入
//! moduleNames 别名与节次映射(mapSection)。

use serde_json::{Map, Value};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;

/// `JwWebViewLoginScreen.kt:1143-1299` `WISEDU_FETCH_JS`(Kotlin 三引号原文,
/// 逐字节移植, 夹具锁)。`TYPE_WISEDU` 分支 `onCapturePage` 直接
/// `evaluateFetchWithTimeout(wv, WISEDU_FETCH_JS)`。`seu` 分支复用本常量
/// 做两处字符串替换, 落地见 `parsers::seu_capture`。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/wisedu_fetch.js");

fn content(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// str(k): JsonPrimitive contentOrNull trim, 缺位空串。
fn str_of(map: &Map<String, Value>, key: &str) -> String {
    content(map.get(key))
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

fn int_of(map: &Map<String, Value>, key: &str) -> Option<i32> {
    let s = str_of(map, key);
    c::to_int(&s)
}

/// JwWiseduParser.weekRuns(SKZC): bitmap → weeks → chaoxing 同口径合段。
fn week_runs(skzc: &str) -> Vec<(i32, i32, i32)> {
    let weeks: Vec<i32> = skzc
        .encode_utf16()
        .enumerate()
        .filter(|(_, ch)| *ch == u16::from(b'1'))
        .map(|(i, _)| i as i32 + 1)
        .collect();
    super::chaoxing::week_runs(&weeks)
}

pub(crate) fn generate_with(
    source: &str,
    module_names: &[&str],
    map_section: &dyn Fn(i32) -> i32,
) -> Vec<Course> {
    let Ok(Value::Object(root)) = c::lenient_json(source) else {
        return Vec::new();
    };
    let Some(datas) = root.get("datas").and_then(Value::as_object) else {
        return Vec::new();
    };
    // moduleNames.firstNotNullOfOrNull { datas[it] as? JsonObject }
    let Some(module) = module_names
        .iter()
        .find_map(|m| datas.get(*m).and_then(Value::as_object))
    else {
        return Vec::new();
    };
    let Some(Value::Array(rows)) = module.get("rows") else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for el in rows {
        let Some(o) = el.as_object() else { continue };
        let name = str_of(o, "KCM");
        if c::is_blank(&name) {
            continue;
        }
        let teacher = str_of(o, "SKJS");
        let room = str_of(o, "JASMC");
        let Some(day) = int_of(o, "SKXQ") else {
            continue;
        };
        let Some(start_node) = int_of(o, "KSJC").map(map_section) else {
            continue;
        };
        let end_node = if o.contains_key("JSJC") {
            match int_of(o, "JSJC").map(map_section) {
                Some(v) => v,
                None => continue,
            }
        } else {
            start_node
        };
        if !(1..=7).contains(&day)
            || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&start_node)
            || !(start_node..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&end_node)
        {
            continue;
        }
        for (sw, ew, ty) in week_runs(&str_of(o, "SKZC")) {
            let mut course = Course::new(&name, &room, &teacher, day, start_node, end_node, sw, ew);
            course.course_type = ty;
            result.push(course);
        }
    }
    result
}

pub fn generate(source: &str) -> Vec<Course> {
    generate_with(source, &["xskcb"], &|dm| dm)
}

/// T8: /jwapp/sys/wdkb/ = 100; xskcb.do = 90; datas.xskcb = 80。
pub fn confidence(source: &str) -> i32 {
    if source.contains("/jwapp/sys/wdkb/") {
        100
    } else if source.contains("xskcb.do") {
        90
    } else if source.contains("datas.xskcb") {
        80
    } else {
        0
    }
}

pub(crate) fn base_matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("/jwapp/sys/wdkb/") {
        out.push("jwapp/sys/wdkb".to_string());
    }
    if source.contains("xskcb.do") {
        out.push("xskcb.do".to_string());
    }
    if source.contains("datas.xskcb") {
        out.push("datas.xskcb.rows".to_string());
    }
    out
}

pub fn matched_features(source: &str) -> Vec<String> {
    base_matched_features(source)
}
