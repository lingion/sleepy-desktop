//! JwQzModernHtml.kt(95 行)直译: 2024 tooltip 与 2017 element-table 两种
//! 现代强智页; features 消费 registry 的 jw-1 实现(语义相同, 单点)。

use scraper::{ElementRef, Html};

use crate::course::Course;

use super::common as c;
use super::qz::convert_base;

pub fn features(source: &str) -> Vec<String> {
    crate::registry::qz_modern_features(source)
}

pub fn parse(source: &str) -> Option<Vec<Course>> {
    let features = features(source);
    if features.iter().any(|f| f == "qz-2024-tooltip") {
        return Some(parse2024(source));
    }
    if features.iter().any(|f| f == "qz-2017-element-table") {
        return Some(parse2017(source));
    }
    None
}

fn children_elements(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

fn sibling_index(el: ElementRef<'_>) -> usize {
    let Some(parent) = el.parent() else { return 0 };
    parent
        .children()
        .filter_map(ElementRef::wrap)
        .position(|node| node.id() == el.id())
        .unwrap_or(0)
}

fn convert(name: &str, teacher: &str, room: &str, time: &str, day: i32) -> Vec<Course> {
    if c::is_blank(name) || c::is_blank(time) {
        return Vec::new();
    }
    // Element("div").text(name)+font 合成(Jsoup .text 实体化)。
    let html = format!(
        "{}<br><font title=\"教师\">{}</font><br><font title=\"上课地点\">{}</font><br><font title=\"周次(节次)\">{}</font>",
        super::zf_variant::escape_text(name),
        super::zf_variant::escape_text(teacher),
        super::zf_variant::escape_text(room),
        super::zf_variant::escape_text(time),
    );
    convert_base(day, 1, &html)
}

fn parse2024(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out = Vec::new();
    for cell in c::by_attr_value(doc.root_element(), "name", "kbDataTd") {
        let day = sibling_index(cell) as i32;
        if !(1..=7).contains(&day) {
            continue;
        }
        for record in c::element_select(cell, "li.qz-toolitiplists") {
            let name = c::element_select_first(record, ".qz-tooltipContent-title")
                .map(|el| c::trim(&c::text(el)).to_string())
                .unwrap_or_default();
            let mut fields: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();
            for field in c::element_select(record, ".qz-tooltipContent-detailitem") {
                let text = c::trim(&c::text(field)).to_string();
                let key =
                    c::trim(text.split_once('：').map(|(a, _)| a).unwrap_or(&text)).to_string();
                let value =
                    c::trim(text.split_once('：').map(|(_, b)| b).unwrap_or("")).to_string();
                fields.insert(key, value);
            }
            let time = fields.get("时间").cloned().unwrap_or_default();
            if c::regex_find(r"\[[^]]+]", &time).is_none() {
                continue;
            }
            out.extend(convert(
                &name,
                fields.get("老师").map(String::as_str).unwrap_or(""),
                fields.get("地点").map(String::as_str).unwrap_or(""),
                &time,
                day,
            ));
        }
    }
    out
}

fn parse2017(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let headers = c::select_first(&doc, ".el-table__header")
        .map(|h| c::element_select(h, "div"))
        .unwrap_or_default();
    let sunday = headers.iter().position(|h| c::text(*h).contains("星期日"));
    let monday = headers.iter().position(|h| c::text(*h).contains("星期一"));
    let sunday_first = matches!((sunday, monday), (Some(s), Some(m)) if s < m);
    let Some(body) = c::select_first(&doc, ".el-table__body tbody") else {
        return Vec::new();
    };
    let rows: Vec<ElementRef> = children_elements(body)
        .into_iter()
        .filter(|r| r.value().name() == "tr")
        .collect();
    let mut out = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        let start = row_index as i32 * 2 + 1;
        let end = start + if row_index == rows.len() - 1 { 2 } else { 1 };
        let cells: Vec<ElementRef> = c::element_select(*row, ".cell[style]")
            .into_iter()
            .filter(|el| {
                el.value()
                    .attr("style")
                    .unwrap_or("")
                    .replace(' ', "")
                    .contains("text-align:center")
            })
            .collect();
        for (column, cell) in cells.iter().enumerate() {
            if column > 6 {
                continue;
            }
            let day = if sunday_first {
                [7, 1, 2, 3, 4, 5, 6][column]
            } else {
                column as i32 + 1
            };
            for record in children_elements(*cell) {
                let fields = children_elements(record);
                let Some(index) = fields
                    .iter()
                    .rposition(|f| c::regex_find(r"\d{1,2}周", &c::text(*f)).is_some())
                else {
                    continue;
                };
                if index < 3 {
                    continue;
                }
                let name = c::trim(&c::text(fields[index - 3])).to_string();
                let teacher = c::trim(&c::text(fields[index - 2])).to_string();
                let time = c::trim(&c::text(fields[index])).to_string();
                let slash: Vec<&str> = time.split('/').collect();
                let (room, schedule) = if slash.len() == 3 && slash[1].contains('节') {
                    (
                        slash[0].trim().to_string(),
                        format!("{}[{}]", slash[2], slash[1]),
                    )
                } else {
                    let room = fields
                        .get(index + 1)
                        .map(|f| c::trim(&c::text(*f)).to_string())
                        .unwrap_or_default();
                    if let Some((whole, groups, _, end)) =
                        c::regex_find(r"^([0-9,，、 -]+)节", &time)
                    {
                        let _ = whole;
                        (
                            room,
                            format!("{}[{}节]", time[end..].to_string(), groups[1]),
                        )
                    } else {
                        (room, format!("{time}[{start}-{end} 节]"))
                    }
                };
                out.extend(convert(
                    &name,
                    &teacher,
                    &room,
                    &schedule.replace("单双", ""),
                    day,
                ));
            }
        }
    }
    out
}
