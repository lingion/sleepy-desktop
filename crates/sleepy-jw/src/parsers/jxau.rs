//! JwJxauParser.kt(47 行, b356e2349)直译: KebiaoTable1 网格,
//! 首列星期标签(.left1 或首 child), td.drop(1) index 4/6 为分隔列不推进
//! node; 空格推进; 任何 rowspan/colspan 属性 != 1 拒整表; node 从 1 步进 2,
//! 366 资源界前置断。courseTableCandidates 首选 #KebiaoTable1 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::school_week_ranges;
use crate::weeks::merge_course_weeks;

use super::common as c;

/// weekday(:39-43): .left1 优先, 否则首 child; 剥「星期」再剥「周」。
fn weekday(row: ElementRef<'_>) -> Option<i32> {
    let label_el = c::by_class(row, "left1")
        .into_iter()
        .next()
        .or_else(|| ch::children(row).into_iter().next())?;
    let text = ch::text(label_el);
    let trimmed = c::trim(&text);
    // removePrefix("星期").removePrefix("周"): 顺序剥离, 第二次作用于第一次结果。
    let after = trimmed.strip_prefix("星期").unwrap_or(trimmed);
    let label = after.strip_prefix("周").unwrap_or(after);
    match label {
        "一" => Some(1),
        "二" => Some(2),
        "三" => Some(3),
        "四" => Some(4),
        "五" => Some(5),
        "六" => Some(6),
        "日" | "天" => Some(7),
        _ => None,
    }
}

/// parseTable(:11-37)。
fn parse_table(grid: ElementRef<'_>) -> Vec<Course> {
    let rows: Vec<ElementRef<'_>> = ch::element_select(grid, "tr")
        .into_iter()
        .filter(|row| {
            ch::parents(*row)
                .into_iter()
                .find(|p| p.value().name() == "table")
                .map(|p| p.id())
                == Some(grid.id())
        })
        .filter(|row| weekday(*row).is_some())
        .collect();
    // 任何行任何 cell 带 rowspan/colspan 且 toIntOrNull != 1 → 整表拒。
    let merged = rows.iter().any(|row| {
        ch::children(*row).into_iter().any(|cell| {
            ["rowspan", "colspan"]
                .iter()
                .any(|attr| ch::has_attr(cell, attr) && c::to_int(&ch::attr(cell, attr)) != Some(1))
        })
    });
    if merged {
        return Vec::new();
    }
    let mut out: Vec<Course> = Vec::new();
    for row in rows {
        let Some(day) = weekday(row) else { continue };
        let mut node = 1;
        let cells = ch::children_tagged(row, &["td"]);
        for (index, cell) in cells.iter().skip(1).enumerate() {
            // 分隔列不推进 node(continue 跳过尾部 node += 2)。
            if index == 4 || index == 6 {
                continue;
            }
            if node >= EXPLICIT_SCHEDULE_RESOURCE_BOUND {
                break;
            }
            for lesson_el in ch::element_select(*cell, "dl") {
                let name = ch::element_select_first(lesson_el, "a")
                    .map(|el| c::trim(&ch::text(el)).to_string())
                    .unwrap_or_default();
                let details = ch::element_select(lesson_el, "dd");
                if name.is_empty() || details.len() < 2 {
                    continue;
                }
                let raw = c::trim(&ch::text(details[1]))
                    .replace("(周)", "")
                    .replace("（周）", "");
                let weeks = school_week_ranges(&raw, true);
                let teacher = c::trim(&ch::text(details[0])).to_string();
                let room = ch::element_select_first(lesson_el, "b")
                    .map(|el| c::trim(&ch::text(el)).to_string())
                    .unwrap_or_default();
                for (first, last, parity) in &weeks {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, node, node + 1, *first, *last);
                    course.course_type = *parity;
                    out.push(course);
                }
            }
            node += 2;
        }
    }
    merge_course_weeks(&out)
}

/// generateCourseList(:8-9)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#KebiaoTable1"), parse_table)
}

fn anchored(source: &str) -> bool {
    let doc = Html::parse_document(source);
    c::by_id(doc.root_element(), "KebiaoTable1").is_some() || !generate(source).is_empty()
}

/// confidence(:45)。
pub fn confidence(source: &str) -> i32 {
    if anchored(source) {
        100
    } else {
        0
    }
}

/// matchedFeatures(:46)。
pub fn matched_features(source: &str) -> Vec<String> {
    if anchored(source) {
        vec!["JXAU/KebiaoTable1".to_string()]
    } else {
        Vec::new()
    }
}
