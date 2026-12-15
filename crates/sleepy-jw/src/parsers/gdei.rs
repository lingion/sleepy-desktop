//! JwGdeiParser.kt(43 行, b356e2349)直译: 行首节次只是该行默认,
//! 每课程 time span>1 时第二个 span 覆盖; 教室剥尾部单层括号后缀。
//! courseTableCandidates(null) 单点消费 table_candidates。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// periods(:11-15): rowLabel 允许行首「第X节(上午)」注记。
fn periods(text: &str, row_label: bool) -> Vec<(i32, i32)> {
    let pattern = if row_label {
        r"第(.+?)节(?:[（(][^()（）]*[）)])?"
    } else {
        r"第(.+?)节"
    };
    let Some(m) = c::match_entire(pattern, c::trim(text)) else {
        return Vec::new();
    };
    school_node_ranges(&m[1])
}

/// parseTable(:16-38)。
fn parse_table(root: ElementRef<'_>) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for row in ch::element_select(root, "tr") {
        // closest("table") == root: 只消费直属本表的行。
        let closest = ch::parents(row)
            .into_iter()
            .find(|p| p.value().name() == "table");
        if closest.map(|p| p.id()) != Some(root.id()) {
            continue;
        }
        let cells = ch::children_tagged(row, &["td"]);
        if cells.len() < 2 {
            continue;
        }
        let defaults = periods(&ch::text(cells[0]), true);
        for (day, cell) in cells.iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            for course in ch::children(*cell) {
                let fields = ch::children(course);
                if fields.len() < 5 {
                    continue;
                }
                let name = c::trim(&ch::text(fields[0])).to_string();
                if name.is_empty() {
                    continue;
                }
                let time = ch::element_select(fields[1], "span");
                if time.is_empty() {
                    continue;
                }
                let nodes = if time.len() > 1 {
                    periods(&ch::text(time[1]), false)
                } else {
                    defaults.clone()
                };
                let weeks = school_week_ranges(
                    &ch::text(time[0]).replace(';', ",").replace('；', ","),
                    false,
                );
                let room_text = ch::text(fields[3]);
                let room_trimmed = c::trim(&room_text);
                let room = match c::regex_find_java_dollar(r"\([^()]*\)$", room_trimmed) {
                    Some((_, _, start, _)) => c::trim(&room_trimmed[..start]).to_string(),
                    None => room_trimmed.to_string(),
                };
                let teacher = c::trim(&ch::text(fields[4])).to_string();
                for (first, last) in &nodes {
                    for (from, to, parity) in &weeks {
                        let mut course =
                            Course::new(&name, &room, &teacher, day, *first, *last, *from, *to);
                        course.course_type = *parity;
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

/// generateCourseList(:9-10): lazy courses 对位每次重算(纯函数)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), None, parse_table)
}

fn has_tbody_or_courses(source: &str) -> bool {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, "tbody").is_some() {
        return true;
    }
    !generate(source).is_empty()
}

/// confidence(:39)。
pub fn confidence(source: &str) -> i32 {
    if has_tbody_or_courses(source) {
        80
    } else {
        0
    }
}

/// matchedFeatures(:40)。
pub fn matched_features(source: &str) -> Vec<String> {
    if has_tbody_or_courses(source) {
        vec!["declared-gdei-tbody".to_string()]
    } else {
        Vec::new()
    }
}
