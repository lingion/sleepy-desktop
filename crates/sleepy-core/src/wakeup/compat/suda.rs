//! WakeUpCompat.parseSuda(:1059-1114)+ JwSudaParser(:1393-1395)对位。
//! 苏大研究生网格: 非居中行是节次行, 居中格是 gutter; rowspan 用显式资源闸折算。

use std::sync::OnceLock;

use fancy_regex::Regex;

use super::bounds::{explicit_schedule_end, EXPLICIT_SCHEDULE_RESOURCE_BOUND};
use super::course::JwCourse;
use super::grammar::{self, java_parse_int, kotlin_trim};
use super::helpers::{contains_ignore_case, distinct_courses, kotlin_is_blank};
use super::html;

pub fn parse_suda(source: &str) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let by_id = |id: &str| {
        html::select(&doc, "[id]")
            .into_iter()
            .find(|el| html::id(*el) == id)
    };
    let Some(table) = by_id("DataGrid1").or_else(|| by_id("MainWork_DataGrid1")) else {
        return Vec::new();
    };
    static WEEKDAY: OnceLock<Regex> = OnceLock::new();
    let weekday = WEEKDAY.get_or_init(|| grammar::match_entire(r"(?:星期|周)[一二三四五六日天]"));
    static DOUBLE_BR: OnceLock<Regex> = OnceLock::new();
    let double_br = DOUBLE_BR.get_or_init(|| grammar::regex(r"(?i)(?:<br\s*/?>\s*){2,}"));
    static BR: OnceLock<Regex> = OnceLock::new();
    let br = BR.get_or_init(|| grammar::regex(r"(?i)<br\s*/?>"));
    static DIGIT_WEEK: OnceLock<Regex> = OnceLock::new();
    let digit_week = DIGIT_WEEK.get_or_init(|| grammar::regex(r"\d周"));
    static WEEK_TOKEN: OnceLock<Regex> = OnceLock::new();
    let week_token = WEEK_TOKEN
        .get_or_init(|| grammar::regex(r"第?\s*(\d+)(?:\s*-\s*(\d+))?\s*周(?:单双|[单双])?"));
    let mut occupied_until = [0i32; 7];
    let mut out = Vec::new();
    let mut node = 0i32;
    let rows = html::element_select(table, "tr").into_iter().filter(|row| {
        html::parents(*row)
            .into_iter()
            .find(|p| p.value().name() == "table")
            .map(|p| p.id() == table.id())
            .unwrap_or(false)
    });
    for row in rows {
        if contains_ignore_case(&html::attr(row, "align"), "center")
            || html::children(row).iter().any(|c| c.value().name() == "th")
        {
            continue;
        }
        if html::children(row).iter().any(|c| {
            weekday
                .is_match(kotlin_trim(&html::text(*c)))
                .unwrap_or(false)
        }) {
            continue;
        }
        node += 1;
        if node > EXPLICIT_SCHEDULE_RESOURCE_BOUND {
            break;
        }
        let mut column = 0usize;
        for cell in html::children_tagged(row, &["td"]) {
            if contains_ignore_case(&html::attr(cell, "align"), "center") {
                continue;
            }
            while column < 7 && occupied_until[column] >= node {
                column += 1;
            }
            if column >= 7 {
                break;
            }
            let day = column as i32 + 1;
            let span: Option<i32> = if html::has_attr(cell, "rowspan") {
                java_parse_int(&html::attr(cell, "rowspan"))
            } else {
                Some(1)
            };
            let end = span.and_then(|s| explicit_schedule_end(node, s));
            occupied_until[column] = match end {
                Some(e) => e,
                None => match span {
                    None => EXPLICIT_SCHEDULE_RESOURCE_BOUND,
                    Some(s) if s > 0 => EXPLICIT_SCHEDULE_RESOURCE_BOUND,
                    Some(_) => node,
                },
            };
            column += 1;
            let Some(end) = end else { continue };
            if kotlin_is_blank(&html::text(cell)) {
                continue;
            }
            let inner = html::inner_html(cell);
            for block in double_br.split(&inner).filter_map(Result::ok) {
                let lines: Vec<String> = br
                    .split(block)
                    .filter_map(Result::ok)
                    .map(html::parse_text)
                    .filter(|l| !kotlin_is_blank(l))
                    .collect();
                let name = lines
                    .iter()
                    .find(|l| l.starts_with("课程:") || l.starts_with("课程："))
                    .map(|l| {
                        let after_colon = l.split_once(':').map(|(_, t)| t).unwrap_or(l.as_str());
                        let after_full = after_colon
                            .split_once('：')
                            .map(|(_, t)| t)
                            .unwrap_or(after_colon);
                        kotlin_trim(after_full).to_string()
                    })
                    .or_else(|| lines.first().cloned())
                    .unwrap_or_default();
                let room = lines
                    .iter()
                    .find(|l| l.starts_with('(') && !l.contains("辅讲教师"))
                    .map(|l| {
                        let after = l.split_once('(').map(|(_, t)| t).unwrap_or("");
                        let before_last = after.rsplit_once(')').map(|(h, _)| h).unwrap_or(after);
                        kotlin_trim(before_last).to_string()
                    })
                    .unwrap_or_default();
                let teacher = lines
                    .iter()
                    .find(|l| l.starts_with("主讲教师:") || l.starts_with("主讲教师："))
                    .map(|l| {
                        let after_colon = l.split_once(':').map(|(_, t)| t).unwrap_or(l.as_str());
                        let after_full = after_colon
                            .split_once('：')
                            .map(|(_, t)| t)
                            .unwrap_or(after_colon);
                        kotlin_trim(after_full).to_string()
                    })
                    .unwrap_or_default();
                if kotlin_is_blank(&name) {
                    continue;
                }
                for line in lines
                    .iter()
                    .filter(|l| digit_week.is_match(l).unwrap_or(false))
                {
                    for token in line.split([';', ',', '；', '，']) {
                        let Some(caps) = week_token.captures(token).ok().flatten() else {
                            continue;
                        };
                        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                        let Some(from) = java_parse_int(g(1)) else {
                            continue;
                        };
                        let to = java_parse_int(g(2)).unwrap_or(from);
                        let course_type = if token.contains("单双") {
                            0
                        } else if token.contains('单') {
                            1
                        } else if token.contains('双') {
                            2
                        } else {
                            0
                        };
                        if from > 0 && to >= from {
                            out.push(JwCourse {
                                course_type,
                                ..JwCourse::new(&name, &room, &teacher, day, node, end, from, to)
                            });
                        }
                    }
                }
            }
        }
    }
    distinct_courses(out)
}

pub const MARKERS: [&str; 4] = [
    "print-schedule-table",
    "default2.aspx",
    "xskbcx.aspx",
    "suda",
];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_suda(source);
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}
