//! JwBfaParser.kt(27 行, b356e2349)直译: studentRecordTable 六显式列,
//! 节次可列不相交区间; 「-」教室归空。courseTableCandidates 首选
//! #studentRecordTable 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// parseTable(:10-23)。
fn parse_table(root: ElementRef<'_>) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for row in ch::element_select(root, "tr") {
        let closest = ch::parents(row)
            .into_iter()
            .find(|p| p.value().name() == "table");
        if closest.map(|p| p.id()) != Some(root.id()) {
            continue;
        }
        let cells = ch::children_tagged(row, &["td"]);
        if cells.len() != 6 {
            continue;
        }
        let name = c::trim(&ch::text(cells[0])).to_string();
        let Some(day) = c::to_int(c::trim(&ch::text(cells[3]))) else {
            continue;
        };
        if name.is_empty() || !(1..=7).contains(&day) {
            continue;
        }
        let room_text = ch::text(cells[5]);
        let room_trimmed = c::trim(&room_text);
        let room = if room_trimmed == "-" {
            ""
        } else {
            room_trimmed
        };
        let teacher = c::trim(&ch::text(cells[1])).to_string();
        let weeks = school_week_ranges(&ch::text(cells[2]), false);
        for (first, last) in school_node_ranges(&ch::text(cells[4])) {
            for (from, to, parity) in &weeks {
                let mut course = Course::new(&name, room, &teacher, day, first, last, *from, *to);
                course.course_type = *parity;
                if !out.contains(&course) {
                    out.push(course);
                }
            }
        }
    }
    out
}

/// generateCourseList(:8-9)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#studentRecordTable"), parse_table)
}

fn anchored(source: &str) -> bool {
    let doc = Html::parse_document(source);
    ch::select_first(&doc, "#studentRecordTable").is_some() || !generate(source).is_empty()
}

/// confidence(:24)。
pub fn confidence(source: &str) -> i32 {
    if anchored(source) {
        100
    } else {
        0
    }
}

/// matchedFeatures(:25)。
pub fn matched_features(source: &str) -> Vec<String> {
    if anchored(source) {
        vec!["studentRecordTable".to_string()]
    } else {
        Vec::new()
    }
}
