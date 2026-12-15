//! JwWhutParser.kt(111 行, b356e2349)直译: 金智 jwapp WHUT 变体。
//! legacyTable(#xqkb .table-class-even)优先 HTML 形态(物理节次原样,
//! 禁 DM 映射); 无表走 JwWiseduParser 内核 + moduleNames 三别名 +
//! sleepyWhutSectionMap 动态节次映射(合法值优先, fallback 表兜底,
//! 表外 DM 原值直通禁丢行)。

use std::collections::HashMap;

use scraper::{ElementRef, Html};
use serde_json::{Map, Value};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use super::wisedu;

/// SECTION_DM_TO_NODE: 1..5 直通, 8..12→6..10, 14..16→11..13(6/7/13 缺位)。
pub fn map_section_dm(dm: i32) -> i32 {
    match dm {
        8 => 6,
        9 => 7,
        10 => 8,
        11 => 9,
        12 => 10,
        14 => 11,
        15 => 12,
        16 => 13,
        _ => dm,
    }
}

/// dynamicSections: org.json optJSONObject("sleepyWhutSectionMap") keys 迭代,
/// key.toIntOrNull>0, opt(key).toString.toIntOrNull 且 1..366; 坏值丢该键。
fn dynamic_sections(source: &str) -> HashMap<i32, i32> {
    let mut out = HashMap::new();
    let Some((root, order)) = c::strict_value_ordered(source) else {
        return out;
    };
    let Some(values) = root.get("sleepyWhutSectionMap").and_then(Value::as_object) else {
        return out;
    };
    // JSONObject.keys() = HashMap 迭代序; 文本首插键序进 java_hash_order。
    let inserted: Vec<String> = match order.child(&["sleepyWhutSectionMap"]) {
        Some(c::KeyOrder::Object(entries)) => entries.iter().map(|(k, _)| k.clone()).collect(),
        _ => values.keys().cloned().collect(),
    };
    for key in c::java_hash_order(values, &inserted) {
        let Some(dm) = c::to_int(&key).filter(|v| *v > 0) else {
            continue;
        };
        let node = values
            .get(&key)
            .map(crate::orgjson::value_to_string)
            .and_then(|s| c::to_int(s.as_str()))
            .filter(|v| (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(v));
        if let Some(node) = node {
            out.insert(dm, node);
        }
    }
    out
}

fn closest_table_id(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    let mut cur = el.parent().and_then(ElementRef::wrap);
    while let Some(p) = cur {
        if p.value().name() == "table" {
            return Some(p.id());
        }
        cur = p.parent().and_then(ElementRef::wrap);
    }
    None
}

/// legacyTable: Jsoup.parse(source).selectFirst("#xqkb .table-class-even")。
fn legacy_table(doc: &Html) -> Option<ElementRef<'_>> {
    c::select_first(doc, "#xqkb .table-class-even")
}

fn legacy_generate(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for row in c::element_select(table, "tr") {
        if closest_table_id(row) != Some(table.id()) {
            continue;
        }
        // row.children().filter td.dropWhile { !hasAttr("style") }
        let cells: Vec<ElementRef<'_>> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "td")
            .collect();
        let first_styled = cells.iter().position(|e| e.value().attr("style").is_some());
        let Some(first_styled) = first_styled else {
            continue;
        };
        for (index, cell) in cells[first_styled..].iter().enumerate() {
            let day = index as i32 + 1;
            if !(1..=7).contains(&day) {
                continue;
            }
            for item in c::element_select(*cell, "a") {
                let name = c::trim(&sleepy_core::wakeup::compat::html::own_text(item)).to_string();
                let children: Vec<ElementRef<'_>> =
                    item.children().filter_map(ElementRef::wrap).collect();
                if name.is_empty() || children.len() < 2 {
                    continue;
                }
                let time = c::trim(&c::text(children[1]))
                    .replace('（', "(")
                    .replace('）', ")");
                let Some(m) = c::match_entire(r"(.+)\(([^()]*)节\)", &time) else {
                    continue;
                };
                let weeks = school_week_ranges(&m[1], false);
                // HTML already contains physical periods. Only the JSON path uses DM mapping.
                for (first, last) in school_node_ranges(&m[2]) {
                    for (from, to, ty) in &weeks {
                        let room_text = c::text(children[0]);
                        let room = c::trim(&room_text);
                        let room = room.strip_prefix('@').unwrap_or(room);
                        let mut course = Course::new(&name, room, "", day, first, last, *from, *to);
                        course.course_type = *ty;
                        if !out.contains(&course) {
                            out.push(course);
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    if let Some(table) = legacy_table(&doc) {
        return legacy_generate(table);
    }
    let dynamic = dynamic_sections(source);
    wisedu::generate_with(source, &["cxxszhxqkb", "cxxskcb", "xskcb"], &|dm| {
        dynamic
            .get(&dm)
            .copied()
            .unwrap_or_else(|| map_section_dm(dm))
    })
}

/// confidence: legacyTable 100 / cxxszhxqkb 96 / cxxskcb.do 95 / cxxskcb 90 /
/// xskcb.do 90 / datas.xskcb 80 / /jwapp/sys/wdkb/ 100 / 否则 0(顺序原样)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if legacy_table(&doc).is_some() {
        return 100;
    }
    if source.contains("cxxszhxqkb") {
        96
    } else if source.contains("cxxskcb.do") {
        95
    } else if source.contains("cxxskcb") {
        90
    } else if source.contains("xskcb.do") {
        90
    } else if source.contains("datas.xskcb") {
        80
    } else if source.contains("/jwapp/sys/wdkb/") {
        100
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = wisedu::base_matched_features(source);
    let doc = Html::parse_document(source);
    if legacy_table(&doc).is_some() {
        out.push("xqkb/table-class-even".to_string());
    }
    if source.contains("cxxszhxqkb") {
        out.push("wdkbby/cxxszhxqkb.do".to_string());
    }
    if source.contains("cxxskcb.do") {
        out.push("kcbcxby/cxxskcb.do".to_string());
    }
    if source.contains("cxxskcb") {
        out.push("datas.cxxskcb.rows".to_string());
    }
    out
}
