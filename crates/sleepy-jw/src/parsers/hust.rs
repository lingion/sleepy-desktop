//! JwHustParser.kt(41 行, b356e2349)直译: .main-page-block 详情卡,
//! 每次会面的时间/教师/教室绑定各自课程目标; 开课对象进 note。
//! schoolWeekRanges/schoolNodeRanges 单点消费。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// generateCourseList(:9-37)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(root) = ch::select_first(&doc, ".main-page-block") else {
        return Vec::new();
    };
    let weekdays = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ];
    let whitespace = c::java_regex(r"\s+");
    let mut out: Vec<Course> = Vec::new();
    for block in ch::children(root) {
        let paragraphs = ch::element_select(block, "p");
        if paragraphs.len() < 3 {
            continue;
        }
        let name = c::trim(&ch::text(paragraphs[0])).to_string();
        if name.is_empty() {
            continue;
        }
        let note = format!("开课对象：{}", c::trim(&ch::text(paragraphs[2])));
        for body in ch::element_select(block, ".search-details-body") {
            for detail in ch::children(body) {
                let boxes = ch::element_select(detail, ".text-box");
                if boxes.len() < 3 {
                    continue;
                }
                // field(:19-22): 全角冒号归一后须以 "$label:" 开头, 取冒号后 trim。
                let field = |index: usize, label: &str| -> Option<String> {
                    let text = c::trim(&ch::text(boxes[index])).replace('：', ":");
                    if !text.starts_with(&format!("{label}:")) {
                        return None;
                    }
                    Some(c::trim(text.split_once(':').map(|x| x.1).unwrap_or("")).to_string())
                };
                let Some(time) = field(0, "时间") else {
                    continue;
                };
                let Some(teacher) = field(1, "教师") else {
                    continue;
                };
                let Some(room) = field(2, "教室") else {
                    continue;
                };
                let parts: Vec<&str> = whitespace.split(&time).filter_map(Result::ok).collect();
                if parts.len() != 3 || !parts[2].ends_with('节') {
                    continue;
                }
                let day = weekdays
                    .iter()
                    .position(|w| *w == parts[1])
                    .map(|i| i as i32 + 1)
                    .unwrap_or(0);
                if !(1..=7).contains(&day) {
                    continue;
                }
                let nodes_text = parts[2].strip_suffix('节').unwrap_or(parts[2]);
                for (first, last) in school_node_ranges(nodes_text) {
                    for (from, to, parity) in school_week_ranges(parts[0], false) {
                        let mut course =
                            Course::new(&name, &room, &teacher, day, first, last, from, to);
                        course.course_type = parity;
                        course.note = note.clone();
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

/// confidence(:39)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, ".main-page-block").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:40)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["main-page-block/search-details-body".to_string()]
    } else {
        Vec::new()
    }
}
