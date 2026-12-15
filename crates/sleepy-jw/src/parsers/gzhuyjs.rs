//! JwGzhuyjsParser.kt(73 行, b356e2349)直译: 广州研究生表 table.tab_0,
//! tbody 直子 tr, 占位图 128 界; 行 4..6 列 1..7 单宽 td 才有课程;
//! div 块六字段, 有效内块自持课程(外包裹不二次解析);
//! schoolWeekRanges/schoolNodeRanges/mergeCourseWeeks 单点消费。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};
use crate::weeks::merge_course_weeks;

use super::common as c;

/// positiveSpan(:66-71): 无属性=1; 非纯数字=null; 1..128 否则 null。
fn positive_span(cell: ElementRef<'_>, attribute: &str) -> Option<i32> {
    if !ch::has_attr(cell, attribute) {
        return Some(1);
    }
    let raw = ch::attr(cell, attribute);
    let text = c::trim(&raw);
    if c::match_entire(r"[0-9]+", text).is_none() {
        return None;
    }
    c::to_int(text).filter(|v| (1..=128).contains(v))
}

/// parseBlock(:55-64)。
fn parse_block(block: ElementRef<'_>, day: i32) -> Vec<Course> {
    let html = ch::inner_html(block);
    let br = c::java_regex(r"(?i)<br\s*/?>");
    let fields: Vec<String> = br
        .split(&html)
        .filter_map(Result::ok)
        .map(|part| c::trim(&ch::parse_text(part)).to_string())
        .collect();
    if fields.len() < 6 || c::is_blank(&fields[0]) {
        return Vec::new();
    }
    let Some(time) = c::match_entire(
        r"^(.+?周(?:[（(][单双]周?[）)])?)\s*(.+?)\s*小节$",
        &fields[4],
    ) else {
        return Vec::new();
    };
    let weeks = school_week_ranges(&time[1], false);
    let nodes_raw = c::trim(&time[2]).replace('到', "-");
    let nodes = school_node_ranges(&nodes_raw);
    let mut out: Vec<Course> = Vec::new();
    for (start_week, end_week, parity) in &weeks {
        for (start_node, end_node) in &nodes {
            let mut course = Course::new(
                &fields[0],
                &fields[5],
                &fields[3],
                day,
                *start_node,
                *end_node,
                *start_week,
                *end_week,
            );
            course.course_type = *parity;
            out.push(course);
        }
    }
    out
}

/// coursesInCell(:45-53): 有效内块自持, 外包裹不得二次解析。
fn courses_in_cell(cell: ElementRef<'_>, day: i32) -> Vec<Course> {
    let candidates: Vec<(ElementRef<'_>, Vec<Course>)> = c::by_tag(cell, "div")
        .into_iter()
        .filter_map(|block| {
            let rows = parse_block(block, day);
            if rows.is_empty() {
                None
            } else {
                Some((block, rows))
            }
        })
        .collect();
    let mut out: Vec<Course> = Vec::new();
    for (block, rows) in &candidates {
        let wrapped = candidates.iter().any(|(other, _)| {
            other.id() != block.id()
                && ch::parents(*other)
                    .into_iter()
                    .any(|p| p.id() == block.id())
        });
        if !wrapped {
            out.extend(rows.iter().cloned());
        }
    }
    out
}

/// generateCourseList(:10-43)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(grid) = ch::select_first(&doc, "table.tab_0") else {
        return Vec::new();
    };
    let Some(body) = ch::children(grid)
        .into_iter()
        .find(|child| child.value().name() == "tbody")
    else {
        return Vec::new();
    };
    let rows: Vec<ElementRef<'_>> = ch::children(body)
        .into_iter()
        .filter(|child| child.value().name() == "tr")
        .collect();
    let mut occupied: HashMap<usize, Vec<i32>> = HashMap::new();
    let mut result: Vec<Course> = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        let mut column = 0;
        let cells: Vec<ElementRef<'_>> = ch::children(*row)
            .into_iter()
            .filter(|cell| cell.value().name() == "td" || cell.value().name() == "th")
            .collect();
        for cell in cells {
            while occupied
                .get(&row_index)
                .map(|cols| cols.contains(&column))
                .unwrap_or(false)
            {
                column += 1;
            }
            let Some(width) = positive_span(cell, "colspan") else {
                return Vec::new();
            };
            let Some(height) = positive_span(cell, "rowspan") else {
                return Vec::new();
            };
            if column > 128 - width || height > 128 - row_index as i32 {
                return Vec::new();
            }
            let columns: Vec<i32> = (column..column + width).collect();
            if columns.iter().any(|col| {
                occupied
                    .get(&row_index)
                    .map(|cols| cols.contains(col))
                    .unwrap_or(false)
            }) {
                return Vec::new();
            }
            for covered_row in row_index + 1..row_index + height as usize {
                let entry = occupied.entry(covered_row).or_default();
                for col in &columns {
                    if !entry.contains(col) {
                        entry.push(*col);
                    }
                }
            }
            // 跨日课程在该源格式无确定星期。
            if (4..=6).contains(&row_index)
                && (1..=7).contains(&column)
                && width == 1
                && cell.value().name() == "td"
            {
                result.extend(courses_in_cell(cell, column));
            }
            column += width;
        }
    }
    merge_course_weeks(&result)
}

/// confidence(:72)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, "table.tab_0").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:73)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["GZHU-post/tab_0".to_string()]
    } else {
        Vec::new()
    }
}
