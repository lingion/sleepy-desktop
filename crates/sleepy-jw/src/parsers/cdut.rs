//! JwCdutParser.kt(103 行, b356e2349)直译: 周网格 .tab1, 第六日列无验证
//! 课程含义(第 5/6 槽都映节五, 跨该列不猜); .tab2 课程代号元数据,
//! 冲突代号移除不静默替换; 非法 span 整行拒, rowspan 整表拒。
//! mergeCourseWeeks 单点消费。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::weeks::merge_course_weeks;

use super::common as c;

/// positiveSpan(:96-101): 无属性=1; 非纯数字=null; 1..84 否则 null。
fn positive_span(cell: ElementRef<'_>, attribute: &str) -> Option<i32> {
    if !ch::has_attr(cell, attribute) {
        return Some(1);
    }
    let raw = ch::attr(cell, attribute);
    let text = c::trim(&raw);
    if c::match_entire(r"[0-9]+", text).is_none() {
        return None;
    }
    c::to_int(text).filter(|v| (1..=84).contains(v))
}

fn closest_class(el: ElementRef<'_>, class: &str) -> Option<ego_tree::NodeId> {
    ch::parents(el)
        .into_iter()
        .find(|p| ch::has_class(*p, class))
        .map(|p| p.id())
}

#[derive(Clone, PartialEq)]
struct CourseMetadata {
    name: String,
    teacher: String,
    credit: f32,
}

/// courseMetadata(:63-94)。
fn course_metadata(doc: &Html) -> HashMap<String, CourseMetadata> {
    let mut result: HashMap<String, CourseMetadata> = HashMap::new();
    let Some(metadata_table) = ch::select_first(doc, ".tab2") else {
        return result;
    };
    let mut conflicting: Vec<String> = Vec::new();
    for cell in c::by_tag(metadata_table, "td") {
        if closest_class(cell, "tab2") != Some(metadata_table.id()) {
            continue;
        }
        let Some(b) = ch::element_select_first(cell, "b") else {
            continue;
        };
        let title = ch::text(b);
        let Some((_, header, _, _)) = c::regex_find(r"\(([^()]+)\)\s*(.*?)\(ID", &title) else {
            continue;
        };
        let base_code = c::trim(&header[1]).to_string();
        let name = c::trim(&header[2]).to_string();
        if name.is_empty() {
            continue;
        }
        let cell_text = ch::text(cell);
        let credit = c::regex_find(r"学分\[([^]]*)]", &cell_text)
            .and_then(|(_, g, _, _)| c::to_float(c::trim(&g[1])))
            .filter(|f| f.is_finite() && *f >= 0.0)
            .unwrap_or(0.0);
        let html = ch::inner_html(cell);
        let details_raw = match html.find("</b>") {
            Some(pos) => &html[pos + "</b>".len()..],
            None => "",
        };
        let br = c::java_regex(r"(?i)<br\s*/?>");
        let details: Vec<&str> = br.split(details_raw).filter_map(Result::ok).collect();
        for detail in details {
            let text = c::trim(&ch::parse_text(detail)).to_string();
            let Some(group) = c::regex_find(r"-\s*([^()]+)\(", &text)
                .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                .filter(|g| !g.is_empty())
            else {
                continue;
            };
            let first = group.chars().next().unwrap();
            let last = group.chars().next_back().unwrap();
            let code = format!("{base_code}{first}{last}");
            let teacher = c::regex_find(r"师\[([^]]*)]", &text)
                .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                .unwrap_or_default();
            let value = CourseMetadata {
                name: name.clone(),
                teacher,
                credit,
            };
            if conflicting.contains(&code) {
                continue;
            }
            match result.get(&code) {
                Some(prior) if *prior != value => {
                    result.remove(&code);
                    conflicting.push(code);
                }
                _ => {
                    result.insert(code, value);
                }
            }
        }
    }
    result
}

/// parseRow(:21-61): 行级失败返回空(整行拒, 不偏移后续行)。
fn parse_row(row: ElementRef<'_>, metadata: &HashMap<String, CourseMetadata>) -> Vec<Course> {
    let cells: Vec<ElementRef<'_>> = ch::children(row)
        .into_iter()
        .filter(|cell| cell.value().name() == "td" || cell.value().name() == "th")
        .collect();
    let Some(label) = cells.first().filter(|cell| ch::has_class(**cell, "td1")) else {
        return Vec::new();
    };
    if positive_span(*label, "colspan") != Some(1) {
        return Vec::new();
    }
    let label_text = ch::text(*label);
    let Some(week) = c::match_entire(r"(?:第\s*)?([0-9]+)\s*周?", c::trim(&label_text))
        .and_then(|m| c::to_int(&m[1]))
        .filter(|w| (1..=366).contains(w))
    else {
        return Vec::new();
    };
    let mut courses: Vec<Course> = Vec::new();
    let mut column = 0;
    for cell in cells.iter().skip(1) {
        let Some(span) = positive_span(*cell, "colspan") else {
            return Vec::new();
        };
        if span > 84 - column {
            return Vec::new();
        }
        let start_column = column;
        column += span;
        // 源只读直接文本: 仅含教室元素的格子是空课位。
        let code = c::trim(&ch::own_text(*cell)).to_string();
        if code.is_empty() {
            continue;
        }
        if start_column / 12 != (column - 1) / 12 {
            return Vec::new();
        }
        let start_in_day = start_column % 12;
        let end_in_day = (column - 1) % 12;
        // 第五/六槽都映节五: 跨未定列不猜, 后续格子保留实际位置。
        if (start_in_day..=end_in_day).contains(&5) {
            continue;
        }
        let start_node = if start_in_day < 5 {
            start_in_day + 1
        } else {
            start_in_day
        };
        let end_node = if end_in_day < 5 {
            end_in_day + 1
        } else {
            end_in_day
        };
        let info = metadata.get(&code);
        let name = info.map(|m| m.name.clone()).unwrap_or_else(|| code.clone());
        let room = ch::element_select_first(*cell, ".roomcss")
            .map(|el| c::trim(&ch::text(el)).to_string())
            .unwrap_or_default();
        let teacher = info.map(|m| m.teacher.clone()).unwrap_or_default();
        let credit = info.map(|m| m.credit).unwrap_or(0.0);
        courses.push(Course {
            credit,
            ..Course::new(
                &name,
                &room,
                &teacher,
                start_column / 12 + 1,
                start_node,
                end_node,
                week,
                week,
            )
        });
    }
    courses
}

/// generateCourseList(:12-19)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(grid) = ch::select_first(&doc, ".tab1") else {
        return Vec::new();
    };
    let rows: Vec<ElementRef<'_>> = ch::element_select(grid, "tr")
        .into_iter()
        .filter(|row| closest_class(*row, "tab1") == Some(grid.id()))
        .collect();
    // rowspan 改变下周坐标: 源对该布局无规则, 整表拒。
    if rows.iter().any(|row| {
        ch::children(*row)
            .into_iter()
            .any(|cell| positive_span(cell, "rowspan") != Some(1))
    }) {
        return Vec::new();
    }
    let metadata = course_metadata(&doc);
    let mut out: Vec<Course> = Vec::new();
    for row in rows {
        out.extend(parse_row(row, &metadata));
    }
    merge_course_weeks(&out)
}

/// confidence(:102)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, ".tab1").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:103)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["CDUT/weekly-tab1".to_string()]
    } else {
        Vec::new()
    }
}
