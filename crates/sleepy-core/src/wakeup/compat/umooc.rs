//! WakeUpCompat.parseUmooc(:1178-1214)+ JwUmoocParser(:1410-1412)对位。
//! timetable 容器 + infolist_hr_common 行; 单元格 id "day-node"; "&lt;&lt;" 分隔多个块。
//! generate 无回退(基线 override 直接返回 parseUmooc)。

use std::sync::OnceLock;

use fancy_regex::Regex;

use super::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use super::course::JwCourse;
use super::grammar::{self, java_parse_int, kotlin_trim};
use super::helpers::kotlin_is_blank;
use super::html;
use super::umooc_weeks::umooc_weeks;
use super::weeks::merge_course_weeks;

pub const MARKERS: [&str; 3] = [
    "timetable",
    "infolist_hr_common",
    "academic/common/security",
];

pub fn generate(source: &str) -> Vec<JwCourse> {
    parse_umooc(source)
}

pub fn parse_umooc(source: &str) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let Some(table) = html::select(&doc, "[id]")
        .into_iter()
        .find(|el| html::id(*el) == "timetable")
    else {
        return Vec::new();
    };
    static HEADER: OnceLock<Regex> = OnceLock::new();
    let header_re = HEADER.get_or_init(|| grammar::regex(r"第\s*(\d+)\s*节"));
    static BR: OnceLock<Regex> = OnceLock::new();
    let br = BR.get_or_init(|| grammar::regex(r"(?i)<br\s*/?>"));
    static DIGIT: OnceLock<Regex> = OnceLock::new();
    let digit = DIGIT.get_or_init(|| grammar::regex(r"\d"));
    static NOT_SLOT: OnceLock<Regex> = OnceLock::new();
    let not_slot = NOT_SLOT.get_or_init(|| grammar::regex(r"\d.*节|T\d"));
    static PARITY: OnceLock<Regex> = OnceLock::new();
    let parity = PARITY.get_or_init(|| grammar::regex(r"[全双单]周"));
    let mut out = Vec::new();
    for row in html::element_select(table, ".infolist_hr_common") {
        let mut header_node: Option<i32> = None;
        for cell in html::children(row) {
            if cell.value().name() == "th" {
                header_node = header_re
                    .captures(&html::text(cell))
                    .ok()
                    .flatten()
                    .and_then(|c| c.get(1))
                    .and_then(|m| java_parse_int(m.as_str()));
            }
            let cell_html = html::inner_html(cell);
            if !cell_html.contains("&lt;&lt;") {
                continue;
            }
            let cell_id = html::id(cell);
            let identity: Vec<&str> = cell_id.split('-').collect();
            if identity.len() != 2 {
                continue;
            }
            let Some(day) = java_parse_int(kotlin_trim(identity[0])) else {
                continue;
            };
            let node = match header_node {
                Some(n) => n,
                None => match java_parse_int(kotlin_trim(identity[1])) {
                    Some(n) => n,
                    None => continue,
                },
            };
            if !(1..=7).contains(&day) || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node) {
                continue;
            }
            for block in cell_html.split("&lt;&lt;").skip(1) {
                let mut lines: Vec<String> = br
                    .split(block)
                    .filter_map(Result::ok)
                    .map(html::parse_text)
                    .collect();
                while lines.last().map(|l| kotlin_is_blank(l)).unwrap_or(false) {
                    lines.pop();
                }
                let name = lines
                    .first()
                    .map(|l| kotlin_trim(l.split(">>").next().unwrap_or("")).to_string())
                    .unwrap_or_default();
                if name.is_empty() || lines.len() < 3 {
                    continue;
                }
                let room = lines[1].clone();
                let teacher = if lines.len() < 5 {
                    lines[1].clone()
                } else {
                    lines[2].clone()
                };
                let weeks_text = lines
                    .iter()
                    .rev()
                    .find(|line| {
                        (digit.is_match(line).unwrap_or(false)
                            && !line.contains("学时")
                            && !line.contains("补课")
                            && !not_slot.is_match(line).unwrap_or(false))
                            || parity.is_match(line).unwrap_or(false)
                    })
                    .map(|l| kotlin_trim(l.split('【').next().unwrap_or("")).to_string())
                    .unwrap_or_default();
                for week in umooc_weeks(&weeks_text) {
                    out.push(JwCourse::new(
                        &name, &room, &teacher, day, node, node, week, week,
                    ));
                }
            }
        }
    }
    merge_course_weeks(&out)
}
