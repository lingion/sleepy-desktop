//! JwZtvtitParser.kt(25 行, b356e2349)直译: 英文星期属性与显式单节
//! lesson 属性, 与 DOM 位置无关; closest("[week]") 含自身。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

/// generateCourseList(:7-22)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in ch::select(&doc, "table.scheduleTable") {
        for info in ch::element_select(table, ".courseInfo") {
            // closest("[week]"): 自身与祖先链首个带 week 属性者(:9)。
            let owner = std::iter::once(info)
                .chain(ch::parents(info))
                .find(|el| ch::has_attr(*el, "week"));
            let Some(owner) = owner else { continue };
            let markers = ["", "mon", "tue", "wed", "thu", "fri", "sat", "sun"];
            let week_attr = ch::attr(owner, "week");
            let day = markers.iter().position(|m| *m == week_attr).unwrap_or(0) as i32;
            // Jsoup selectFirst 含根自身: owner 自己可带 lesson。
            let Some(node) = c::by_attr(owner, "lesson")
                .into_iter()
                .next()
                .map(|el| ch::attr(el, "lesson"))
                .and_then(|s| c::to_int(&s))
            else {
                continue;
            };
            let name = c::trim(
                &ch::element_select(info, "span:not([class])")
                    .iter()
                    .map(|span| ch::text(*span))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .to_string();
            if name.is_empty()
                || !(1..=7).contains(&day)
                || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node)
            {
                continue;
            }
            let room = c::element_select_first(info, ".place")
                .map(|el| c::trim(&ch::text(el)).to_string())
                .unwrap_or_default();
            let teacher = c::element_select_first(info, ".teacher")
                .map(|el| c::trim(&ch::text(el)).to_string())
                .unwrap_or_default();
            let Some(weeks_raw) =
                c::element_select_first(info, ".WeekDetail").map(|el| ch::text(el))
            else {
                continue;
            };
            for (from, to, parity) in school_week_ranges(&weeks_raw, false) {
                let mut course = Course::new(&name, &room, &teacher, day, node, node, from, to);
                course.course_type = parity;
                if !out.contains(&course) {
                    out.push(course);
                }
            }
        }
    }
    out
}

/// confidence(:23)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select(&doc, "table.scheduleTable").is_empty() {
        0
    } else {
        100
    }
}

/// matchedFeatures(:24)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["scheduleTable".to_string(), "week-lesson".to_string()]
    } else {
        Vec::new()
    }
}
