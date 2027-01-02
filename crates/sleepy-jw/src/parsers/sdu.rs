//! JwSduParser.kt(28 行, b356e2349)直译: ysjddDataTableId 是单节
//! 教学安排列表, 固定列位 ≥12 td; 教室取 cells.last()。
//! courseTableCandidates 首选 #ysjddDataTableId 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// parseTable(:12-24)。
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
        if cells.len() < 12 {
            continue;
        }
        let name = c::trim(&ch::text(cells[2])).to_string();
        let Some(day) = c::to_int(c::trim(&ch::text(cells[9]))) else {
            continue;
        };
        let Some(node) = c::to_int(c::trim(&ch::text(cells[10]))) else {
            continue;
        };
        if name.is_empty()
            || !(1..=7).contains(&day)
            || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node)
        {
            continue;
        }
        let room = c::trim(&ch::text(*cells.last().unwrap())).to_string();
        let teacher = c::trim(&ch::text(cells[7])).to_string();
        for (from, to, parity) in school_week_ranges(&ch::text(cells[8]), false) {
            let mut course = Course::new(&name, &room, &teacher, day, node, node, from, to);
            course.course_type = parity;
            if !out.contains(&course) {
                out.push(course);
            }
        }
    }
    out
}

/// generateCourseList(:9-10)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#ysjddDataTableId"), parse_table)
}

fn anchored(source: &str) -> bool {
    let doc = Html::parse_document(source);
    c::by_id(doc.root_element(), "ysjddDataTableId").is_some() || !generate(source).is_empty()
}

/// confidence(:26)。
pub fn confidence(source: &str) -> i32 {
    if anchored(source) {
        100
    } else {
        0
    }
}

/// matchedFeatures(:27)。
pub fn matched_features(source: &str) -> Vec<String> {
    if anchored(source) {
        vec!["ysjddDataTableId".to_string()]
    } else {
        Vec::new()
    }
}
