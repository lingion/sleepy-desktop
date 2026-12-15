//! JwCnuParser.kt(39 行, b356e2349)直译: 声明式 curriculum-item 布局,
//! 八列一格沟槽九列两格; 字段全限本 item(整格 select 会混多课);
//! timing 全串 matchEntire 周[节] 双段。
//! schoolWeekRanges/schoolNodeRanges/mergeCourseWeeks 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};
use crate::weeks::merge_course_weeks;

use super::common as c;

/// tables(:7): 含 curriculum-item 的 tbody 全集。
fn tables(doc: &Html) -> Vec<ElementRef<'_>> {
    ch::select(doc, "tbody")
        .into_iter()
        .filter(|table| ch::element_select_first(*table, ".curriculum-item").is_some())
        .collect()
}

/// generateCourseList(:9-35)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in tables(&doc) {
        for row in ch::children_tagged(table, &["tr"]) {
            let cells = ch::children_tagged(row, &["td"]);
            let gutters = match cells.len() {
                8 => 1i32,
                9 => 2,
                _ => continue,
            };
            for (index, cell) in cells.iter().enumerate() {
                let day = index as i32 - gutters + 1;
                if !(1..=7).contains(&day) {
                    continue;
                }
                for item in c::by_class(*cell, "curriculum-item") {
                    // parents().takeWhile { it != cell }: 嵌套 item 由外层负责, 内层跳过。
                    if ch::parents(item)
                        .into_iter()
                        .take_while(|p| p.id() != cell.id())
                        .any(|p| ch::has_class(p, "curriculum-item"))
                    {
                        continue;
                    }
                    // Jsoup select 含根自身: item 即 div[0], 四内层 div 占 1..4。
                    let fields = c::by_tag(item, "div");
                    if fields.len() != 5 {
                        continue;
                    }
                    let span_text = c::elements_text(&ch::element_select(item, "span"));
                    let name =
                        c::trim(span_text.splitn(2, " 查看更多").next().unwrap_or("")).to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let timing_text = ch::text(fields[3]);
                    let Some(timing) =
                        c::match_entire(r"(.+)周\[([^\[\]]+)节]", c::trim(&timing_text))
                    else {
                        continue;
                    };
                    let weeks = school_week_ranges(&timing[1], false);
                    let nodes = school_node_ranges(&timing[2]);
                    let room = c::trim(&ch::text(fields[4])).to_string();
                    let teacher = c::trim(&ch::text(fields[2])).to_string();
                    for (from, to, parity) in &weeks {
                        for (first, last) in &nodes {
                            let mut course =
                                Course::new(&name, &room, &teacher, day, *first, *last, *from, *to);
                            course.course_type = *parity;
                            out.push(course);
                        }
                    }
                }
            }
        }
    }
    merge_course_weeks(&out)
}

/// confidence(:37)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if !tables(&doc).is_empty() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:38)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["CNU/curriculum-item".to_string()]
    } else {
        Vec::new()
    }
}
