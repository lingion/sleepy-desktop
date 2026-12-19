//! JwHbmzuParser.kt(31 行, b356e2349)直译: HBMZU 网格从周一与
//! 第 1-2 节起, 无表头偏移; explicitSchedulePair 单点。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::explicit_schedule_pair;
use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// generateCourseList(:7-27)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(root) = ch::select_first(&doc, ".list_table.tac") else {
        return Vec::new();
    };
    let rows: Vec<_> = ch::element_select(root, "tr")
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
    for (index, row) in rows.iter().enumerate() {
        let Some((first, last)) = explicit_schedule_pair(index as i32 + 1) else {
            continue;
        };
        for (column, cell) in ch::children_tagged(*row, &["td"]).iter().enumerate() {
            let day = column as i32 + 1;
            if !(1..=7).contains(&day) {
                continue;
            }
            for item in ch::element_select(*cell, "p") {
                let spans = ch::element_select(item, "span");
                if spans.len() < 4 {
                    continue;
                }
                let name = c::trim(&ch::text(spans[0])).to_string();
                if name.is_empty() {
                    continue;
                }
                let room = c::trim(&ch::text(spans[2])).to_string();
                let teacher = c::trim(&ch::text(spans[3])).to_string();
                for (from, to, parity) in school_week_ranges(&ch::text(spans[1]), false) {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, first, last, from, to);
                    course.course_type = parity;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// confidence(:28)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, ".list_table.tac").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:29)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["list_table/tac".to_string()]
    } else {
        Vec::new()
    }
}
