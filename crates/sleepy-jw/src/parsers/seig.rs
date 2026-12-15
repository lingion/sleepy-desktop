//! JwSeigParser.kt(43 行, b356e2349)直译: 声明式网格含标签列每数据行双节,
//! 表须含星期一/二/三全文证据; 合并格无证据整表拒;
//! 末括号切名与字段, 末字段方括号教室, 周 token 列表合段。
//! weekIntList2WeekBeanList(kingosoft 单点)/explicitSchedulePair 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::explicit_schedule_pair;
use crate::course::Course;

use super::common as c;
use super::kingosoft::week_int_list_to_week_bean_list;

/// tables(:7-9): text 同时含星期一/二/三的 table 全集。
fn tables(doc: &Html) -> Vec<ElementRef<'_>> {
    ch::select(doc, "table")
        .into_iter()
        .filter(|table| {
            let text = ch::text(*table);
            ["星期一", "星期二", "星期三"]
                .iter()
                .all(|label| text.contains(label))
        })
        .collect()
}

/// generateCourseList(:11-39)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let whitespace = c::java_regex(r"\s+");
    let mut out: Vec<Course> = Vec::new();
    for table in tables(&doc) {
        // 位置格式无合并格证据: 任何显式 rowspan/colspan != "1" 整表拒。
        let merged = ch::element_select(table, "td, th").into_iter().any(|cell| {
            ["rowspan", "colspan"]
                .iter()
                .any(|attr| ch::has_attr(cell, attr) && ch::attr(cell, attr) != "1")
        });
        if merged {
            continue;
        }
        let rows: Vec<ElementRef<'_>> = ch::element_select(table, "tr")
            .into_iter()
            .filter(|row| {
                ch::parents(*row)
                    .into_iter()
                    .find(|p| p.value().name() == "table")
                    .map(|p| p.id())
                    == Some(table.id())
            })
            .skip(1)
            .collect();
        for (index, row) in rows.iter().enumerate() {
            let Some((first_node, last_node)) = explicit_schedule_pair(index as i32 + 1) else {
                continue;
            };
            // Kotlin withIndex: 标签列占 index 0, 周一=index 1, day 即索引本身。
            for (day, cell) in ch::children_tagged(*row, &["td"]).iter().enumerate() {
                let day = day as i32;
                if !(1..=7).contains(&day) {
                    continue;
                }
                let cell_text = ch::text(*cell);
                let text = c::trim(&cell_text);
                let Some(opening) = text.rfind('(') else {
                    continue;
                };
                if opening == 0 || !text.ends_with(')') {
                    continue;
                }
                let name = c::trim(&text[..opening]).to_string();
                let inner = c::trim(&text[opening + 1..text.len() - 1]);
                let fields: Vec<&str> = whitespace.split(inner).filter_map(Result::ok).collect();
                if name.is_empty() || fields.len() < 4 {
                    continue;
                }
                let Some(room_match) = c::match_entire(r"\[(.*)]", fields[fields.len() - 1]) else {
                    continue;
                };
                let room = &room_match[1];
                // subList(2, lastIndex): 不含末字段(教室)。
                let mut weeks: Vec<Option<i32>> = Vec::new();
                for token in &fields[2..fields.len() - 1] {
                    weeks.push(
                        c::match_entire(r"([0-9]+)周?", token).and_then(|m| c::to_int(&m[1])),
                    );
                }
                if weeks
                    .iter()
                    .any(|w| w.map(|w| !(1..=366).contains(&w)).unwrap_or(true))
                {
                    continue;
                }
                let mut ordered: Vec<i32> = weeks.into_iter().flatten().collect();
                ordered.sort_unstable();
                ordered.dedup();
                for (from, to, parity) in week_int_list_to_week_bean_list(&ordered) {
                    let mut course =
                        Course::new(&name, room, fields[1], day, first_node, last_node, from, to);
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

/// confidence(:41)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if !tables(&doc).is_empty() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:42)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["declared-seig-grid".to_string()]
    } else {
        Vec::new()
    }
}
