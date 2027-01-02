//! JwEcjtuParser.kt(60 行, b356e2349)直译: 声明版 table_border 布局,
//! 显式节次列表可含空洞; br 分行块态机, 非法排期行仍终结自己的块。
//! legacyDhuEcjtuRows 共享 dhu 模块单点。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};
use crate::weeks::merge_course_weeks;

use super::common as c;
use super::dhu::legacy_dhu_ecjtu_rows;

/// generateCourseList(:8-53)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(source_table) = ch::select_first(&doc, "table.table_border") else {
        return Vec::new();
    };
    let Some(rows) = legacy_dhu_ecjtu_rows(source_table) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in &rows {
        if row
            .iter()
            .find(|cell| cell.column == 0)
            .map(|cell| c::trim(&ch::text(cell.element)) == "节次")
            .unwrap_or(false)
        {
            continue;
        }
        for cell in row {
            if !(1..=7).contains(&cell.column) || cell.column_span != 1 {
                continue;
            }
            let html = ch::inner_html(cell.element);
            let br = c::java_regex(r"(?i)<br\s*/?>");
            let lines: Vec<String> = br
                .split(&html)
                .filter_map(Result::ok)
                .map(|part| c::trim(&ch::parse_text(part)).to_string())
                .filter(|line| !line.is_empty())
                .collect();
            let mut block_start = 0usize;
            let ws = c::java_regex(r"\s+");
            for (index, line) in lines.iter().enumerate() {
                if line.contains('@') || index == block_start {
                    continue;
                }
                let fields: Vec<&str> = ws.split(line).filter_map(Result::ok).collect();
                let previous = &lines[index - 1];
                // 非法排期行仍终结自己的块, 后面的名字不得继承(:23 注释)。
                let looks_like_schedule = previous.contains('@')
                    || ((2..=3).contains(&fields.len())
                        && fields
                            .last()
                            .map(|f| f.chars().any(|ch| ch.is_ascii_digit()))
                            .unwrap_or(false));
                if !looks_like_schedule {
                    continue;
                }
                let name = &lines[block_start];
                let old_start = block_start;
                block_start = index + 1;
                if !(2..=3).contains(&fields.len()) || c::is_blank(name) || name.contains('@') {
                    continue;
                }
                let weeks = school_week_ranges(fields[fields.len() - 2], false);
                let nodes = school_node_ranges(fields[fields.len() - 1]);
                if weeks.is_empty() || nodes.is_empty() {
                    continue;
                }
                let (teacher, room) = if fields.len() == 3 {
                    (fields[0].to_string(), String::new())
                } else if index > old_start + 1 && previous.contains('@') {
                    // substringBefore/After('@') 未命中返回原串; 此处已保证含 @。
                    let (before, after) = previous.split_once('@').unwrap();
                    (c::trim(before).to_string(), c::trim(after).to_string())
                } else {
                    (String::new(), String::new())
                };
                for (first, last) in &nodes {
                    for (from, to, parity) in &weeks {
                        let mut course = Course::new(
                            name,
                            &room,
                            &teacher,
                            cell.column,
                            *first,
                            *last,
                            *from,
                            *to,
                        );
                        course.course_type = *parity;
                        out.push(course);
                    }
                }
            }
        }
    }
    merge_course_weeks(&out)
}

/// confidence(:55)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, "table.table_border").is_some() {
        90
    } else {
        0
    }
}

/// matchedFeatures(:56)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["ECJTU/table_border".to_string()]
    } else {
        Vec::new()
    }
}
