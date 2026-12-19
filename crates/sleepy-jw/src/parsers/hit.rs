//! JwHitParser.kt(55 行, b356e2349)直译: 哈工大 xfyq_con/xszp 课表。
//! head 标签切段, 首段有产出即返回; 8/9 列行, 节次列头 schoolNodeRanges;
//! 单元格 br/◇ 切行, [周段] 行起 arrangement, 前行非周段行为课名(lastName);
//! arrangement 正则教师[周段](单双)周教室; 显式"第N-M节"覆盖行头节次;
//! 收尾 valid 过滤(day 1..7/node>=1/week 1..366)。
//! 基类 confidence/matchedFeatures 未覆写(恒 0/空)。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// arrangement(:53): 教师[周段](单双)?周?教室。
const ARRANGEMENT: &str = r"([^，\[\]]*)\[([0-9,，\-单双周()]+)](?:([单双])?周)?([^，]*)";

/// generateCourseList(:6-50)。
pub fn generate(source: &str) -> Vec<Course> {
    let head_re = c::java_regex(r"(?i)</?head[^>]*>");
    let node_re = c::java_regex(r"第([0-9,，\-]+)节");
    let br_re = c::java_regex(r"(?i)<br\s*/?>|◇");
    let arrangement_re = c::java_regex(ARRANGEMENT);
    for fragment in head_re.split(source) {
        let fragment = fragment.ok();
        let Some(fragment) = fragment else { continue };
        let document = Html::parse_document(fragment);
        let table = ch::select_first(&document, ".xfyq_con")
            .or_else(|| c::by_id(document.root_element(), "xszp"));
        let Some(table) = table else { continue };
        let mut output: Vec<Course> = Vec::new();
        for row in c::by_tag(table, "tr") {
            let cells = c::by_tag(row, "td");
            let node_column = match cells.len() {
                8 => 0usize,
                9 => 1,
                _ => continue,
            };
            let node_text = node_re
                .captures(&ch::text(cells[node_column]))
                .ok()
                .flatten()
                .map(|m| m[1].to_string());
            let Some(node_text) = node_text else { continue };
            let row_nodes = school_node_ranges(&node_text);
            for (day_index, cell) in cells[node_column + 1..].iter().enumerate() {
                if day_index > 6 {
                    continue;
                }
                let cell_html = ch::inner_html(*cell);
                let lines: Vec<String> = br_re
                    .split(&cell_html)
                    .filter_map(|it| it.ok())
                    .map(|it| {
                        let doc = Html::parse_document(it);
                        c::trim(&ch::text(doc.root_element())).to_string()
                    })
                    .filter(|it| !it.is_empty())
                    .collect();
                let is_week_line =
                    |line: &str| line.contains('[') && line.contains(']') && line.contains('周');
                let starts: Vec<usize> = lines
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| is_week_line(l))
                    .map(|(i, _)| i)
                    .collect();
                let mut last_name = String::new();
                for (arrangement_index, &begin) in starts.iter().enumerate() {
                    let preceding = begin
                        .checked_sub(1)
                        .and_then(|i| lines.get(i))
                        .cloned()
                        .unwrap_or_default();
                    if !preceding.is_empty() && !is_week_line(&preceding) {
                        last_name = preceding;
                    }
                    if last_name.is_empty() {
                        continue;
                    }
                    let next = starts.get(arrangement_index + 1).copied();
                    let end = match next {
                        Some(next) if next > begin + 1 => next - 1,
                        Some(next) => next,
                        None => lines.len(),
                    };
                    let raw = lines[begin..end].join("");
                    let explicit_nodes = node_re
                        .captures(&raw)
                        .ok()
                        .flatten()
                        .map(|m| m[1].to_string());
                    let nodes = match explicit_nodes {
                        None => row_nodes.clone(),
                        Some(explicit) => school_node_ranges(&explicit),
                    };
                    let matches: Vec<_> = arrangement_re
                        .captures_iter(&raw)
                        .filter_map(|m| m.ok())
                        .collect();
                    if matches.is_empty() {
                        continue;
                    }
                    for m in matches {
                        let g = |i: usize| m.get(i).map(|x| x.as_str()).unwrap_or("");
                        let teacher = c::trim(g(1)).to_string();
                        let raw_weeks = format!("{}{}", g(2), g(3));
                        let room_before = g(4).split('第').next().unwrap_or("");
                        let room = c::trim(room_before)
                            .trim_start_matches('[')
                            .trim_end_matches(']')
                            .to_string();
                        for &(first, last) in &nodes {
                            for (start, finish, parity) in school_week_ranges(&raw_weeks, false) {
                                if (start..=finish).all(|it| parity != 0 && it % 2 != parity % 2) {
                                    continue;
                                }
                                let mut course = Course::new(
                                    &last_name,
                                    &room,
                                    &teacher,
                                    day_index as i32 + 1,
                                    first,
                                    last,
                                    start,
                                    finish,
                                );
                                course.course_type = parity;
                                output.push(course);
                            }
                        }
                    }
                }
            }
        }
        let valid: Vec<Course> = output
            .into_iter()
            .filter(|it| {
                (1..=7).contains(&it.day)
                    && it.start_node >= 1
                    && it.end_node >= it.start_node
                    && (1..=366).contains(&it.start_week)
                    && (it.start_week..=366).contains(&it.end_week)
            })
            .collect();
        if !valid.is_empty() {
            return valid;
        }
    }
    Vec::new()
}

/// JwParser 基类默认(:41)。
pub fn confidence(_source: &str) -> i32 {
    0
}

/// JwParser 基类默认(:47)。
pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
