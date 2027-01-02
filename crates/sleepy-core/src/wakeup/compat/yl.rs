//! WakeUpCompat.parseYl(:1217-1244)+ JwYlParser(:1417-1422)对位。
//! 奕联嵌套课程盒; 首列是节次 gutter(day=0 基下标被 1..7 闸跳过)。

use super::course::JwCourse;
use super::grammar::{java_parse_int, kotlin_trim};
use super::helpers::{ascii_number_runs, distinct_courses, parse_week_tokens};
use super::html;

pub const MARKERS: [&str; 3] = ["CourseTimeTable-styles-timeTable", "lyuapServer", "奕联"];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let parsed = parse_yl(source);
    if parsed.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        parsed
    }
}

pub fn parse_yl(source: &str) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let Some(table) = html::select_first(
        &doc,
        "div[class*=app-components-CourseTimeTable-styles-timeTable]",
    ) else {
        return Vec::new();
    };
    let Some(body) = html::element_select_first(table, "tbody") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in html::element_select(body, "tr") {
        for (day0, cell) in html::children_tagged(row, &["td"]).into_iter().enumerate() {
            let day = day0 as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            for course_box in html::element_select(
                cell,
                "div[class*=app-components-CourseTimeTable-styles-courseBox]",
            ) {
                let fields = html::children(course_box);
                if fields.len() < 5 {
                    continue;
                }
                let name = kotlin_trim(&html::text(fields[0])).to_string();
                let timing = html::children(fields[1]);
                if name.is_empty() || timing.len() < 3 {
                    continue;
                }
                let nodes: Vec<i32> = ascii_number_runs(&html::text(timing[2]))
                    .into_iter()
                    .filter_map(java_parse_int)
                    .collect();
                let Some(&start) = nodes.first() else {
                    continue;
                };
                let end = *nodes.last().unwrap();
                if start < 1 || end < start {
                    continue;
                }
                let room_text = html::text(fields[3]);
                let room = kotlin_trim(room_text.split('(').next().unwrap_or("")).to_string();
                let teacher = kotlin_trim(&html::text(fields[4])).to_string();
                for (from, to, course_type) in parse_week_tokens(&html::text(timing[1])) {
                    if from >= 1 && to >= from {
                        out.push(JwCourse {
                            course_type,
                            ..JwCourse::new(&name, &room, &teacher, day, start, end, from, to)
                        });
                    }
                }
            }
        }
    }
    distinct_courses(out)
}
