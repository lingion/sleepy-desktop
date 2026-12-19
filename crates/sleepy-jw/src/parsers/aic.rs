//! JwAicParser.kt(42 行, b356e2349)直译: 学期表按源片段锁定
//! (table#table 起点到下一 table 起点之间含 getScheduleNew.do),
//! 行号即节次含空行, withIndex 标签列占 0 故 day 即索引;
//! 缺 weekDetail 抛基线 IllegalArgumentException。
//! schoolWeekRanges 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// registry 异常字段口径: "${simpleName}: ${message.take(60)}"。
fn err(class: &str, message: &str) -> String {
    let brief: String = message.chars().take(60).collect();
    format!("{class}: {brief}")
}

/// table(:7-16): 学期标记可能在表后 script; 片段按相邻 table#table 起点切界。
fn semester_table<'a>(doc: &'a Html, source: &str) -> Option<ElementRef<'a>> {
    let starts =
        c::java_regex(r#"(?i)<table\b[^>]*\bid\s*=\s*(?:"table"|'table'|table(?=[\s>]))[^>]*>"#);
    let ranges: Vec<usize> = starts
        .find_iter(source)
        .filter_map(Result::ok)
        .map(|m| m.start())
        .collect();
    for (index, start) in ranges.iter().enumerate() {
        let end = ranges.get(index + 1).copied().unwrap_or(source.len());
        let fragment = &source[*start..end];
        if fragment.contains("getScheduleNew.do") {
            let frag_doc = Html::parse_fragment(fragment);
            // 片段文档首个 table#table; 生命周期挂在调用方 doc 上不可行,
            // 改为在整文档中找同一起点位置的表: 片段解析后按结构在 doc 内定位。
            let Some(frag_table) = ch::select_first(&frag_doc, "table#table") else {
                continue;
            };
            let signature = ch::inner_html(frag_table);
            for table in ch::select(doc, "table#table") {
                if ch::inner_html(table) == signature {
                    return Some(table);
                }
            }
        }
    }
    None
}

/// generateCourseList(:18-38) total 化: 基线异常经 Err 透出。
pub fn generate_result(source: &str) -> Result<Vec<Course>, String> {
    let doc = Html::parse_document(source);
    let root = semester_table(&doc, source)
        .ok_or_else(|| err("IllegalArgumentException", "请选择学期课表后再导入"))?;
    let rows: Vec<ElementRef<'_>> = ch::element_select(root, "tr")
        .into_iter()
        .filter(|row| {
            ch::parents(*row)
                .into_iter()
                .find(|p| p.value().name() == "table")
                .map(|p| p.id())
                == Some(root.id())
        })
        .collect();
    let mut out: Vec<Course> = Vec::new();
    for (node, row) in rows.iter().enumerate() {
        let node = node as i32;
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node) {
            continue;
        }
        // Kotlin withIndex: 标签列占 index 0, 周一=index 1, day 即索引本身。
        for (day, cell) in ch::children_tagged(*row, &["td"]).iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            for item in c::by_class(*cell, "courseInfo") {
                let name = ch::children(item)
                    .first()
                    .map(|first| c::trim(&ch::text(*first)).to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let Some(week_detail) = ch::element_select_first(item, ".weekDetail") else {
                    return Err(err("IllegalArgumentException", "请选择学期课表后再导入"));
                };
                let weeks = school_week_ranges(&ch::text(week_detail), false);
                let teacher =
                    c::trim(&c::elements_text(&ch::element_select(item, ".teacher"))).to_string();
                let room =
                    c::trim(&c::elements_text(&ch::element_select(item, ".place"))).to_string();
                for (from, to, parity) in weeks {
                    let mut course = Course::new(&name, &room, &teacher, day, node, node, from, to);
                    course.course_type = parity;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// generateCourseList total 化接缝(测试直调面): 异常吞掉返回空。
pub fn generate(source: &str) -> Vec<Course> {
    generate_result(source).unwrap_or_default()
}

/// confidence(:40)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if semester_table(&doc, source).is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:41)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["table/getScheduleNew.do".to_string()]
    } else {
        Vec::new()
    }
}
