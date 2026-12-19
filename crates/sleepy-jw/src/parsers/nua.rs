//! JwNuaParser.kt(36 行, b356e2349)直译: 南艺打印节次 4/5 之间
//! 插入中午节(打印 5..29 → 实际 +1, 中午=5); 任一 token 非法拒该 part。
//! courseTableCandidates(null) 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// parseTable(:11-32)。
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
        if cells.len() < 5 {
            continue;
        }
        let name = c::trim(&ch::text(cells[0])).to_string();
        if name.is_empty() {
            continue;
        }
        let time_text = ch::text(cells[3]);
        let time_trimmed = c::trim(&time_text);
        let ws = c::java_regex(r"\s+");
        let parts: Vec<&str> = ws.split(time_trimmed).filter_map(Result::ok).collect();
        if parts.len() < 2 {
            continue;
        }
        let weeks = school_week_ranges(parts[0], false);
        let room = c::trim(&ch::text(cells[4])).to_string();
        let teacher = c::trim(&ch::text(cells[1])).to_string();
        for part in &parts[1..] {
            let Some(m) = c::match_entire(r"周([一二三四五六日天])(.+)", part) else {
                continue;
            };
            let marker = m[1].replace('天', "日");
            let Some(pos) = "一二三四五六日".find(&marker) else {
                continue;
            };
            let day = ("一二三四五六日"[..pos].chars().count() + 1) as i32;
            let mut nodes: Vec<i32> = Vec::new();
            let mut invalid = false;
            for token in c::split_chars(&m[2], &[',', '，']) {
                let node = if token == "中午" {
                    Some(5)
                } else {
                    c::to_int(&token).filter(|n| (1..=29).contains(n)).map(|n| {
                        if n >= 5 {
                            n + 1
                        } else {
                            n
                        }
                    })
                };
                match node {
                    Some(n) => nodes.push(n),
                    None => {
                        invalid = true;
                        break;
                    }
                }
            }
            if invalid {
                continue;
            }
            let joined = nodes
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            for (first, last) in school_node_ranges(&joined) {
                for (from, to, parity) in &weeks {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, first, last, *from, *to);
                    course.course_type = *parity;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// generateCourseList(:8-9)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), None, parse_table)
}

fn anchored(source: &str) -> bool {
    let doc = Html::parse_document(source);
    ch::select_first(&doc, "table").is_some() || !generate(source).is_empty()
}

/// confidence(:33)。
pub fn confidence(source: &str) -> i32 {
    if anchored(source) {
        80
    } else {
        0
    }
}

/// matchedFeatures(:34)。
pub fn matched_features(source: &str) -> Vec<String> {
    if anchored(source) {
        vec!["declared-nua-last-table".to_string()]
    } else {
        Vec::new()
    }
}
