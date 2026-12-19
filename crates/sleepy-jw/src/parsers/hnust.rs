//! JwHnustParser.kt(62 行, b356e2349)直译: kbtable 单元格内独立课程/教师/
//! 周次/教室块。现代协议(oldQzType=-1)不按 CSS 可见性过滤; 显式旧模式
//! 0=只收隐藏块, 1=只收可见块。note = 课名后多余标题行 join("\n")。

use scraper::{ElementRef, Html};

use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

fn parent_elements<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    let mut out = Vec::new();
    let mut cur = el.parent().and_then(ElementRef::wrap);
    while let Some(p) = cur {
        out.push(p);
        cur = p.parent().and_then(ElementRef::wrap);
    }
    out
}

fn closest_table_id(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    parent_elements(el)
        .into_iter()
        .find(|p| p.value().name() == "table")
        .map(|p| p.id())
}

/// div 自身 style display:none(IGNORE_CASE, 不含 !important 分支)。
fn is_hidden(div: ElementRef<'_>) -> bool {
    c::regex_find_java_dollar(
        r"(?i)(?:^|;)\s*display\s*:\s*none\s*(?:;|$)",
        div.value().attr("style").unwrap_or(""),
    )
    .is_some()
}

pub fn generate(source: &str, old_qz_type: i32) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(table) = c::by_id(doc.root_element(), "kbtable") else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in c::element_select(table, "tr") {
        if closest_table_id(row) != Some(table.id()) {
            continue;
        }
        let cells: Vec<ElementRef> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "td")
            .collect();
        for (index, cell) in cells.iter().enumerate() {
            let day = index as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            for div in c::element_select(*cell, "div[id]") {
                let id = div.value().attr("id").unwrap_or("");
                let before_dash = id.split_once('-').map(|(a, _)| a).unwrap_or(id);
                let Some(pair) = c::to_int(before_dash) else {
                    continue;
                };
                if !(1..=15).contains(&pair) {
                    continue;
                }
                if c::match_entire(r"[0-9]+-[^\s]+", id).is_none() {
                    continue;
                }
                if !c::element_select(div, "div[id]").is_empty() {
                    continue;
                }
                let hidden = is_hidden(div);
                if (old_qz_type == 0 && !hidden) || (old_qz_type == 1 && hidden) {
                    continue;
                }
                let br = c::java_regex(r"(?i)<br\s*/?>");
                let fields: Vec<String> = br
                    .split(&div.inner_html())
                    .flatten()
                    .map(|part| {
                        c::trim(&c::text(Html::parse_fragment(part).root_element())).to_string()
                    })
                    .collect();
                let mut block_start = 0usize;
                for i in 0..fields.len() {
                    if i < block_start + 2 || i + 1 >= fields.len() || !fields[i].contains('周') {
                        continue;
                    }
                    let start = block_start;
                    // 非法周次字段同样结束自己的块, 禁把课名偷给下一门。
                    block_start = i + 2;
                    let headings: Vec<&String> = fields[start..i - 1]
                        .iter()
                        .skip_while(|f| c::is_blank(f))
                        .collect();
                    let Some(name) = headings.first().filter(|f| !c::is_blank(f)) else {
                        continue;
                    };
                    let weeks = school_week_ranges(&fields[i], false);
                    for (from, to, parity) in weeks {
                        let mut course = Course::new(
                            name,
                            &fields[i + 1],
                            &fields[i - 1],
                            day,
                            pair * 2 - 1,
                            pair * 2,
                            from,
                            to,
                        );
                        course.course_type = parity;
                        course.note = headings[1..]
                            .iter()
                            .map(|s| s.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        out.push(course);
                    }
                }
            }
        }
    }
    // distinct(): 全字段保序去重(本族 credit 恒 0.0)。
    let mut distinct: Vec<Course> = Vec::new();
    for course in out {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    distinct
}

/// T8: kbtable + style 元素 + div[id] = 100; 仅 style = 80; 仅 kbtable = 60。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    if c::by_id(root, "kbtable").is_none() {
        return 0;
    }
    let has_style = !c::by_attr(root, "style").is_empty();
    let has_id_div = !c::element_select(root, "div[id]").is_empty();
    if has_style && has_id_div {
        100
    } else if has_style {
        80
    } else {
        60
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut features = Vec::new();
    if source.contains("kbtable") {
        features.push("id=kbtable".to_string());
    }
    if source.contains("display:none") || source.contains("display: none") {
        features.push("div[style=display:none]".to_string());
    }
    if c::regex_find(r#"div[^>]+id="\d+-\d+""#, source).is_some() {
        features.push("div id=N-M".to_string());
    }
    features
}
