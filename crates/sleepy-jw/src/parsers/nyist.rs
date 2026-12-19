//! JwNyistParser.kt(45 行, b356e2349)直译: course-content 分组,
//! time 五段正则(周段可多 token 各带单双); 任一 token 非法拒整 item。
//! schoolNodeRanges/schoolWeekRanges/mergeCourseWeeks 单点消费。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};
use crate::weeks::merge_course_weeks;

use super::common as c;

const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

/// generateCourseList(:9-33)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for group in ch::select(&doc, ".course-content") {
        let name = ch::element_select_first(group, ".name")
            .map(|el| c::trim(&ch::text(el)).to_string())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        for item in ch::element_select(group, ".course-item-list") {
            let time = ch::element_select_first(item, "div.time > p.content")
                .map(|el| c::trim(&ch::text(el)).to_string())
                .unwrap_or_default();
            let Some(m) = c::match_entire(
                r"(.+?)\s+(周[一二三四五六日])\s+([0-9,，\-]+)节\s+([0-9]{2}:[0-9]{2})\s*[~～-]\s*([0-9]{2}:[0-9]{2})",
                &time,
            ) else {
                continue;
            };
            let day = WEEKDAYS
                .iter()
                .position(|d| *d == m[2])
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            if !(1..=7).contains(&day) {
                continue;
            }
            let nodes = school_node_ranges(&m[3]);
            let start_time = m[4].clone();
            let end_time = m[5].clone();
            if !Course::is_valid_time_range(&start_time, &end_time) {
                continue;
            }
            let weeks_raw = c::trim(&m[1]);
            let ws = c::java_regex(r"\s+");
            let tokens: Vec<&str> = ws.split(weeks_raw).filter_map(Result::ok).collect();
            let mut weeks: Vec<Vec<(i32, i32, i32)>> = Vec::new();
            for token in &tokens {
                let ranges =
                    match c::match_entire(r"第\[([0-9]+(?:-[0-9]+)?)\]周(\([单双]\))?", token) {
                        Some(week) => school_week_ranges(&format!("{}{}", week[1], week[2]), false),
                        None => Vec::new(),
                    };
                weeks.push(ranges);
            }
            if weeks.iter().any(|w| w.is_empty()) {
                continue;
            }
            let teacher = ch::element_select_first(item, "div.teacher > p.content")
                .map(|el| c::trim(&ch::text(el)).to_string())
                .unwrap_or_default();
            let room = ch::element_select_first(item, "div.address > p.content")
                .map(|el| c::trim(&ch::text(el)).to_string())
                .unwrap_or_default();
            for (first_node, last_node) in &nodes {
                for (first_week, last_week, parity) in weeks.iter().flatten() {
                    let mut course = Course::new(
                        &name,
                        &room,
                        &teacher,
                        day,
                        *first_node,
                        *last_node,
                        *first_week,
                        *last_week,
                    );
                    course.course_type = *parity;
                    course.start_time = start_time.clone();
                    course.end_time = end_time.clone();
                    out.push(course);
                }
            }
        }
    }
    merge_course_weeks(&out)
}

/// confidence(:35)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, ".course-content .course-item-list").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:36)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["NYIST/course-content".to_string()]
    } else {
        Vec::new()
    }
}
