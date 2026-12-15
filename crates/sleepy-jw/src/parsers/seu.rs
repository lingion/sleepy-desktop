//! JwSeuParser.kt(193 行, b356e2349)直译: 东南大学金智 jwapp 网关课表 JSON。
//! v1 直接数组 / v2 {datas:{xskcb:{rows:[]}}} 包装 / root["data"] 数组兜底。
//! SKZC 全 0/1 非空才是位图(全 0 明确无课, 不回退 ZCMC); 缺失或非法回退 ZCMC。
//! SKXQ/KSJC/JSJC 是 contentOrNull 直接 toIntOrNull(不 trim); KCM/SKJS/JASMC trim。
//! 上游协议参考 sakimidare/SEUTimetable(Apache-2.0), 仅字段映射, 代码自写。

use serde_json::Value;

use crate::course::Course;
use crate::parity::adjusted_range;

use super::common as c;

/// kotlinx Json { isLenient } total 化入口(ustc 同款记档)。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(c::trim(source)).ok()
}

/// JsonPrimitive.contentOrNull: 字符串/数字/布尔内容文本, null/容器 None。
fn primitive_content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// o[key]?.jsonPrimitive.contentOrNull(不 trim)。
fn raw_content(map: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    map.get(key).and_then(primitive_content)
}

/// String.cleanNull(:179-180): lowercase=="null" → ""。
fn clean_null(s: &str) -> String {
    if s.to_lowercase() == "null" {
        String::new()
    } else {
        s.to_string()
    }
}

/// parseWeekBitmap(:112-132): '1' 位 index+1; 恒差 2 → 单段单双; 否则连续段合并。
pub fn parse_week_bitmap(skzc: &str) -> Vec<(i32, i32, i32)> {
    let weeks: Vec<i32> = skzc
        .chars()
        .enumerate()
        .filter(|(_, bit)| *bit == '1')
        .map(|(index, _)| index as i32 + 1)
        .collect();
    if weeks.is_empty() {
        return Vec::new();
    }
    if weeks.len() > 1 && weeks.windows(2).all(|w| w[1] - w[0] == 2) {
        let first = weeks[0];
        let last = weeks[weeks.len() - 1];
        return vec![(first, last, if first % 2 == 1 { 1 } else { 2 })];
    }
    let mut ranges = Vec::new();
    let mut start = weeks[0];
    let mut end = start;
    for &week in &weeks[1..] {
        if week == end + 1 {
            end = week;
        } else {
            ranges.push((start, end, 0));
            start = week;
            end = week;
        }
    }
    ranges.push((start, end, 0));
    ranges
}

/// parseWeekRanges(:148-177): 剥周全角括号转半角, 逗号分段;
/// 单/双标记按段内检测(混合串两段各自成立); 段内 '-' splitn 2。
pub fn parse_week_ranges(zcmc: &str) -> Vec<(i32, i32, i32)> {
    if c::is_blank(zcmc) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let clean = zcmc.replace('周', "").replace('（', "(").replace('）', ")");
    for seg in clean
        .split([',', '，'])
        .map(|it| c::trim(it))
        .filter(|it| !it.is_empty())
    {
        let type_int = if seg.contains('单') {
            1
        } else if seg.contains('双') {
            2
        } else {
            0
        };
        let bare = seg.replace("(单)", "").replace("(双)", "");
        if bare.contains('-') {
            let mut parts = bare.splitn(2, '-').map(|p| c::trim(p));
            let Some(a) = parts.next().and_then(c::to_int) else {
                continue;
            };
            let b = parts.next().and_then(c::to_int).unwrap_or(a);
            let (sw, ew) = adjusted_range(a, b, type_int);
            out.push((sw, ew, type_int));
        } else {
            let Some(v) = c::to_int(&bare) else { continue };
            out.push((v, v, 0));
        }
    }
    out
}

/// generateCourseList(:46-109)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let arr: &Vec<Value> = match &root {
        Value::Array(arr) => arr,
        Value::Object(map) => {
            let rows = map
                .get("datas")
                .and_then(Value::as_object)
                .and_then(|datas| datas.get("xskcb"))
                .and_then(Value::as_object)
                .and_then(|xskcb| xskcb.get("rows"))
                .and_then(Value::as_array);
            match rows.or_else(|| map.get("data").and_then(Value::as_array)) {
                Some(arr) => arr,
                None => return Vec::new(),
            }
        }
        _ => return Vec::new(),
    };
    let mut out: Vec<Course> = Vec::new();
    for element in arr {
        let Some(o) = element.as_object() else {
            continue;
        };
        let name = raw_content(o, "KCM")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        if c::is_blank(&name) {
            continue;
        }
        let teacher = clean_null(
            &raw_content(o, "SKJS")
                .map(|s| c::trim(&s).to_string())
                .unwrap_or_default(),
        );
        let room = clean_null(
            &raw_content(o, "JASMC")
                .map(|s| c::trim(&s).to_string())
                .unwrap_or_default(),
        );
        let Some(day) = raw_content(o, "SKXQ").and_then(|s| c::to_int(&s)) else {
            continue;
        };
        let Some(start_node) = raw_content(o, "KSJC").and_then(|s| c::to_int(&s)) else {
            continue;
        };
        let end_node = raw_content(o, "JSJC")
            .and_then(|s| c::to_int(&s))
            .unwrap_or(start_node);
        let zcmc = raw_content(o, "ZCMC").unwrap_or_default();
        let skzc = raw_content(o, "SKZC").unwrap_or_default();
        // 全 0/1 非空才是位图; 全 0 明确无课不回退 ZCMC。
        let week_ranges = if !skzc.is_empty() && skzc.chars().all(|ch| ch == '0' || ch == '1') {
            parse_week_bitmap(&skzc)
        } else {
            parse_week_ranges(&zcmc)
        };
        for (sw, ew, ty) in week_ranges {
            let mut course = Course::new(
                &name,
                &room,
                &teacher,
                day.clamp(1, 7),
                start_node.max(1),
                end_node.max(start_node),
                sw,
                ew,
            );
            course.course_type = ty;
            out.push(course);
        }
    }
    out
}

/// confidence(:182-186): "KCM"+"ZCMC" 带引号 90, 裸 70。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"KCM\"") && source.contains("\"ZCMC\"") {
        90
    } else if source.contains("KCM") && source.contains("ZCMC") {
        70
    } else {
        0
    }
}

/// matchedFeatures(:188-192): KCM/ZCMC/SKXQ 三锚带引号检测。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("\"KCM\"") {
        out.push("KCM".to_string());
    }
    if source.contains("\"ZCMC\"") {
        out.push("ZCMC".to_string());
    }
    if source.contains("\"SKXQ\"") {
        out.push("SKXQ".to_string());
    }
    out
}
