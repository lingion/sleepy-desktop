//! JwQzTimetableParser.kt(103 行)直译: #timetable 详细视图, 显式节次
//! 在每门课的 title 字段内; linkedSet 保序去重。隐藏 kbcontent 仍消费。

use std::collections::HashSet;

use scraper::{ElementRef, Html};

use crate::course::Course;

use super::common as c;

fn children_elements(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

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

fn weekday(text: &str) -> Option<i32> {
    let trimmed = c::trim(text);
    let label = trimmed.strip_prefix("星期").unwrap_or(trimmed);
    let label = label.strip_prefix('周').unwrap_or(label);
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

/// Element.isHidden: hidden 属性或 style display:none(IGNORE_CASE)。
fn is_hidden(el: ElementRef<'_>) -> bool {
    el.value().attr("hidden").is_some()
        || c::regex_find(
            r"(?i)display\s*:\s*none",
            el.value().attr("style").unwrap_or(""),
        )
        .is_some()
}

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(table) = c::select_first(&doc, "table#timetable") else {
        return Vec::new();
    };
    let mut courses: Vec<Course> = Vec::new();
    let mut seen: HashSet<CourseKey> = HashSet::new();
    let mut days: Vec<i32> = (1..=7).collect();
    for row in c::element_select(table, "tr") {
        if closest_table_id(row) != Some(table.id()) {
            continue;
        }
        let cells: Vec<ElementRef> = children_elements(row)
            .into_iter()
            .filter(|e| e.value().name() == "td" || e.value().name() == "th")
            .collect();
        let header_days: Vec<i32> = cells
            .iter()
            .filter_map(|cell| weekday(&c::text(*cell)))
            .collect();
        if header_days.len() == 7 {
            let mut distinct = header_days.clone();
            distinct.sort_unstable();
            distinct.dedup();
            if distinct.len() == 7 {
                days = header_days;
                continue;
            }
        }
        if !(7..=9).contains(&cells.len()) {
            continue;
        }
        let day_cells = &cells[cells.len() - 7..];
        if day_cells.iter().any(|cell| {
            cell.value()
                .attr("colspan")
                .and_then(c::to_int)
                .map(|n| n > 1)
                .unwrap_or(false)
        }) {
            continue;
        }
        for (index, cell) in day_cells.iter().enumerate() {
            for content in c::by_class(*cell, "kbcontent") {
                if parent_elements(content).into_iter().any(|p| {
                    p.id() != cell.id() && p.value().classes().any(|cls| cls == "kbcontent")
                }) {
                    continue;
                }
                let dashes = c::java_regex(r"-{5,}");
                for fragment in dashes.split(&content.inner_html()).flatten() {
                    parse_block(fragment, days[index], &mut courses, &mut seen);
                }
            }
        }
    }
    courses
}

fn parse_block(html: &str, day: i32, courses: &mut Vec<Course>, seen: &mut HashSet<CourseKey>) {
    let block_doc = Html::parse_fragment(html);
    let block = block_doc.root_element();
    // block.select(".item-box, script, style").remove(): 收集后逐个断链。
    let mut removed: Vec<ego_tree::NodeId> = c::element_select(block, ".item-box, script, style")
        .iter()
        .map(|el| el.id())
        .collect();
    removed.dedup();
    let mut block_doc = block_doc;
    for id in removed {
        if let Some(mut node) = block_doc.tree.get_mut(id) {
            node.detach();
        }
    }
    let block = block_doc.root_element();
    let Some(time_el) = c::element_select_first(block, "[title='周次(节次)']") else {
        return;
    };
    let time = c::text(time_el).to_string();
    let Some((whole, groups, sec_start, _)) = c::regex_find(r"\[([0-9\s,，、-]+)节\]", &time)
    else {
        return;
    };
    let delims = c::java_regex(r"[-,，、\s]+");
    let mut nodes: Vec<i32> = Vec::new();
    for token in delims.split(&groups[1]).flatten() {
        if token.is_empty() {
            continue;
        }
        let Some(n) = c::to_int(token) else { return };
        nodes.push(n);
    }
    if nodes.is_empty() || nodes.iter().any(|n| *n <= 0) || nodes.windows(2).any(|w| w[0] >= w[1]) {
        return;
    }
    let has_comma = c::regex_find(r"[,，、]", &whole).is_some();
    let node_ranges: Vec<(i32, i32)> = if nodes.len() <= 2 && !has_comma {
        vec![(*nodes.first().unwrap(), *nodes.last().unwrap())]
    } else {
        let mut runs: Vec<(i32, i32)> = Vec::new();
        let mut start = nodes[0];
        let mut end = start;
        for node in &nodes[1..] {
            if *node != end + 1 {
                runs.push((start, end));
                start = *node;
            }
            end = *node;
        }
        runs.push((start, end));
        runs
    };
    // 课名 = 无 title 的 font 前缀, 过滤 hidden, join("")。
    let mut name_parts = String::new();
    for font in c::element_select(block, "font") {
        if font.value().attr("title").is_some() {
            break;
        }
        if is_hidden(font) {
            continue;
        }
        name_parts.push_str(&c::text(font));
    }
    let name = c::trim(&name_parts).to_string();
    if c::is_blank(&name) {
        return;
    }
    let teacher = {
        let primary = c::trim(&c::elements_text(&c::element_select(
            block,
            "[title='老师']",
        )))
        .to_string();
        if primary.is_empty() {
            c::trim(&c::elements_text(&c::element_select(
                block,
                "[title='教师']",
            )))
            .to_string()
        } else {
            primary
        }
    };
    let room = format!(
        "{}{}",
        c::trim(&c::elements_text(&c::element_select(
            block,
            "[title='教室']"
        ))),
        c::trim(&c::elements_text(&c::element_select(
            block,
            "[title='分组']"
        ))),
    );
    let week_text = time[..sec_start]
        .replace('（', "(")
        .replace('）', ")")
        .replace('，', ",");
    let segments: Vec<&str> = week_text.split(',').collect();
    let has_local_parity = segments[..segments.len().saturating_sub(1)]
        .iter()
        .any(|s| s.contains('单') || s.contains('双'));
    let global_parity = if has_local_parity {
        0
    } else if week_text.contains('单') && !week_text.contains('双') {
        1
    } else if week_text.contains('双') && !week_text.contains('单') {
        2
    } else {
        0
    };
    let strip = c::java_regex(r"[()周单双\s]");
    for segment in segments {
        let ty = if segment.contains('单') {
            1
        } else if segment.contains('双') {
            2
        } else {
            global_parity
        };
        let normalized = strip.replace_all(segment, "");
        let normalized = normalized.as_ref();
        let Some(range) = c::match_entire(r"(\d+)(?:-(\d+))?", normalized) else {
            continue;
        };
        let Some(start) = c::to_int(&range[1]) else {
            continue;
        };
        let end = if range[2].is_empty() {
            start
        } else {
            let Some(end) = c::to_int(&range[2]) else {
                continue;
            };
            end
        };
        if start <= 0 || end < start {
            continue;
        }
        let first = if ty != 0 && start % 2 != ty % 2 {
            start + 1
        } else {
            start
        };
        if first > end {
            continue;
        }
        for (start_node, end_node) in &node_ranges {
            let mut course = Course::new(
                &name,
                &room,
                &teacher,
                day,
                *start_node,
                *end_node,
                first,
                end,
            );
            course.course_type = ty;
            let key = full_key(&course);
            if seen.insert(key) {
                courses.push(course);
            }
        }
    }
}

/// JwCourse data class equals: 全 13 字段参与去重(credit 按位比较)。
#[derive(Clone, PartialEq, Eq, Hash)]
struct CourseKey {
    name: String,
    room: String,
    teacher: String,
    day: i32,
    start_node: i32,
    end_node: i32,
    start_week: i32,
    end_week: i32,
    course_type: i32,
    start_time: String,
    end_time: String,
    credit_bits: u32,
    note: String,
}

fn full_key(c: &Course) -> CourseKey {
    CourseKey {
        name: c.name.clone(),
        room: c.room.clone(),
        teacher: c.teacher.clone(),
        day: c.day,
        start_node: c.start_node,
        end_node: c.end_node,
        start_week: c.start_week,
        end_week: c.end_week,
        course_type: c.course_type,
        start_time: c.start_time.clone(),
        end_time: c.end_time.clone(),
        credit_bits: c.credit.to_bits(),
        note: c.note.clone(),
    }
}
