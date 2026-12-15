//! JwGlietParser.kt(42 行, b356e2349)直译: 声明版 GLIET 网格,
//! 行索引 5 是第 11 节、索引 6 是第 13 节(单节); explicitSchedulePair 单点。
//! 外层课程容器只拍平一次, 嵌套 div 不得重复解析。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::explicit_schedule_pair;
use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// tables(:6): role=presentation 且整表文本含「第1、2节」。
fn tables(doc: &Html) -> Vec<ElementRef<'_>> {
    ch::select(doc, "table[role=presentation]")
        .into_iter()
        .filter(|t| ch::text(*t).contains("第1、2节"))
        .collect()
}

/// generateCourseList(:7-36)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in tables(&doc) {
        let rows: Vec<ElementRef<'_>> = ch::element_select(table, "tr")
            .into_iter()
            .filter(|row| {
                ch::parents(*row)
                    .into_iter()
                    .find(|p| p.value().name() == "table")
                    .map(|p| p.id())
                    == Some(table.id())
            })
            .collect();
        for (row_index, row) in rows.iter().enumerate() {
            let Some((first, _)) = explicit_schedule_pair(row_index as i32 + 1) else {
                continue;
            };
            let last = if first > 10 { first } else { first + 1 };
            for (day, cell) in ch::children_tagged(*row, &["td"]).iter().enumerate() {
                let day = day as i32;
                if !(1..=7).contains(&day) {
                    continue;
                }
                // 祖先链到 cell 为止无 div 的外层容器(:16-18)。
                for block in ch::element_select(*cell, "div") {
                    let nested = ch::parents(block)
                        .into_iter()
                        .take_while(|p| p.id() != cell.id())
                        .any(|p| p.value().name() == "div");
                    if nested {
                        continue;
                    }
                    let html = ch::inner_html(block);
                    let re = c::java_regex(r"(?i)<br\s*/?>");
                    let lines: Vec<String> = re
                        .split(&html)
                        .filter_map(Result::ok)
                        .map(|part| c::trim(&ch::parse_text(part)).to_string())
                        .collect();
                    let starts: Vec<usize> = lines
                        .iter()
                        .enumerate()
                        .filter(|(_, line)| line.starts_with("课号:"))
                        .map(|(i, _)| i)
                        .collect();
                    for (position, start) in starts.iter().enumerate() {
                        let end = starts.get(position + 1).copied().unwrap_or(lines.len());
                        let fields = &lines[*start..end];
                        let Some(name) = fields.get(1).filter(|n| !c::is_blank(n)) else {
                            continue;
                        };
                        let teacher_raw = &fields[0];
                        let teacher = match c::regex_find(r"^课号:[0-9]+", teacher_raw) {
                            Some((_, _, _, stop)) => c::trim(&teacher_raw[stop..]).to_string(),
                            None => c::trim(teacher_raw).to_string(),
                        };
                        for line in fields.iter().skip(2) {
                            let Some(m) = c::match_entire(r"^\(([^()]*)\)(.*)$", line) else {
                                continue;
                            };
                            let room = c::trim(&m[2]).to_string();
                            for (from, to, parity) in school_week_ranges(&m[1], false) {
                                let mut course =
                                    Course::new(name, &room, &teacher, day, first, last, from, to);
                                course.course_type = parity;
                                if !out.contains(&course) {
                                    out.push(course);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// confidence(:37)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if tables(&doc).is_empty() {
        0
    } else {
        100
    }
}

/// matchedFeatures(:38)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["GLIET/presentation-grid".to_string()]
    } else {
        Vec::new()
    }
}
