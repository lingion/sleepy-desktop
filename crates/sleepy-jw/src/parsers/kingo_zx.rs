//! JwKingoZxParser.kt(154 行, b356e2349)直译: Kingosoft 正选报告
//! (#pageRpt 第 11 列 / #reportArea 第 13 列) + 旧星期网格(#xkinfo/#reportArea)。
//! table#mytable 走 core parseKingoSuperHtml(core-4, 禁重复翻译)。
//! distinct() = 保序全局去重; credit = toFloatOrNull 有限且非负。

use std::collections::BTreeSet;

use scraper::{ElementRef, Html};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::school_node_ranges;

use super::common as c;

/// 报表房间分隔符 EN SPACE(U+2002), 基线源码 e2 80 82 逐字。
const REPORT_SPACE: char = '\u{2002}';

/// Kotlin trim(vararg chars): 两端剥指定字符集。
fn trim_chars(s: &str, chars: &[char]) -> String {
    s.trim_matches(|ch| chars.contains(&ch)).to_string()
}

fn children_elements(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

fn td_children(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    children_elements(el)
        .into_iter()
        .filter(|e| e.value().name() == "td")
        .collect()
}

fn closest_table_id(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    let mut cur = el.parent().and_then(ElementRef::wrap);
    while let Some(p) = cur {
        if p.value().name() == "table" {
            return Some(p.id());
        }
        cur = p.parent().and_then(ElementRef::wrap);
    }
    None
}

/// distinct() 保序全字段去重(credit 含在内, PartialEq 即全字段)。
fn distinct(courses: Vec<Course>) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for course in courses {
        if !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    for (selector, timing_column) in [("#pageRpt", 10usize), ("#reportArea", 12usize)] {
        let Some(outer) = c::select_first(&doc, selector) else {
            continue;
        };
        let mut reports = Vec::new();
        for table in c::element_select(outer, "table") {
            reports.extend(parse_report(table, timing_column));
        }
        let reports = distinct(reports);
        if !reports.is_empty() {
            return reports;
        }
    }
    if c::select_first(&doc, "table#mytable").is_some() {
        let mut errors = Vec::new();
        return sleepy_core::wakeup::compat::kingo::parse_kingo_super_html(source, &mut errors)
            .iter()
            .map(super::kingo::from_core)
            .collect();
    }
    let grid = c::select_first(&doc, "#xkinfo table")
        .or_else(|| c::select_first(&doc, "#reportArea table"));
    grid.map(|table| distinct(parse_grid(table)))
        .unwrap_or_default()
}

pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if c::select_first(&doc, "#pageRpt table, #reportArea table").is_some() {
        90
    } else if c::select_first(
        &doc,
        "table#mytable td.td, #xkinfo table td.td, #reportArea table td.td",
    )
    .is_some()
    {
        85
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let mut features = Vec::new();
    if c::select_first(&doc, "#pageRpt table").is_some() {
        features.push("pageRpt-report".to_string());
    }
    if c::select_first(&doc, "#reportArea table").is_some() {
        features.push("reportArea-report".to_string());
    }
    if c::select_first(&doc, "table#mytable td.td").is_some() {
        features.push("mytable-grid".to_string());
    }
    if c::select_first(&doc, "#xkinfo table td.td").is_some() {
        features.push("xkinfo-grid".to_string());
    }
    if c::select_first(&doc, "#reportArea table td.td").is_some() {
        features.push("reportArea-grid".to_string());
    }
    features
}

/// parseReport(:44-78): timing 单元格 br → 换行, wholeText 逐行解析。
fn parse_report(table: ElementRef<'_>, timing_column: usize) -> Vec<Course> {
    let mut out = Vec::new();
    for row in c::element_select(table, "tr") {
        if closest_table_id(row) != Some(table.id()) {
            continue;
        }
        let cells = td_children(row);
        if cells.len() <= timing_column {
            continue;
        }
        // substringAfter(']', ""): 无 ] 时空串(默认空, 非 Kotlin 默认原串)。
        let name = c::trim(
            c::text(cells[1])
                .split_once(']')
                .map(|(_, tail)| tail)
                .unwrap_or(""),
        )
        .to_string();
        if c::is_blank(&name) {
            continue;
        }
        let teachers = c::element_select(cells[4], "a");
        let teacher = if teachers.is_empty() {
            c::trim(c::text(cells[4]).split('[').next().unwrap_or("")).to_string()
        } else {
            teachers
                .iter()
                .map(|t| c::trim(c::text(*t).split('[').next().unwrap_or("")).to_string())
                .collect::<Vec<_>>()
                .join(" & ")
        };
        let credit = c::to_float(c::trim(&c::text(cells[2])))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        for line in sleepy_core::wakeup::compat::html::whole_text_with_breaks(cells[timing_column])
            .split('\n')
            .map(c::trim)
            .filter(|l| !c::is_blank(l))
            .map(str::to_string)
            .collect::<Vec<_>>()
        {
            let timing = c::trim(
                line.split('/')
                    .next()
                    .unwrap_or(&line)
                    .split(REPORT_SPACE)
                    .next()
                    .unwrap_or(&line),
            )
            .to_string();
            let day_match = c::regex_find(r"(?:星期|周)([一二三四五六日天])", &timing)
                .or_else(|| c::regex_find(r"\A([一二三四五六日天])(?=\s)", &timing));
            let Some((day_text, groups, start, end)) = day_match else {
                continue;
            };
            let Some(day) = day_number(&groups[1]) else {
                continue;
            };
            let after_day = c::trim(&timing[end..]).to_string();
            let Some((_, section_groups, section_start, section_end)) = c::regex_find(
                r"\A(?:\[\s*)?(?:第)?([0-9]+(?:\s*[-,]\s*[0-9]+)*)节\s*]?",
                &after_day,
            ) else {
                continue;
            };
            let sections = school_node_ranges(&section_groups[1]);
            if sections.is_empty()
                || sections.iter().any(|(first, last)| {
                    !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(first)
                        || !(*first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(last)
                })
            {
                continue;
            }
            let _ = section_start;
            let _ = day_text;
            // 支持 [weeks] day [sections] 与 day sections weeks 两种序。
            let before_day = trim_chars(&timing[..start], &['[', ']', ' ']);
            let week_spec = if before_day.chars().any(|ch| ch.is_ascii_digit()) {
                before_day.clone()
            } else {
                trim_chars(&after_day[section_end..], &['[', ']', ' '])
            };
            let room = c::trim(if line.contains('/') {
                line.split_once('/').map(|(_, tail)| tail).unwrap_or(&line)
            } else {
                line.split_once(REPORT_SPACE)
                    .map(|(_, tail)| tail)
                    .unwrap_or("")
            })
            .to_string();
            let room = if c::is_blank(&room) && name.ends_with('m') {
                "在线".to_string()
            } else {
                room
            };
            for (first, last, ty) in week_runs(
                &week_spec,
                day_text.chars().count() == 1,
                before_day.chars().any(|ch| ch.is_ascii_digit()),
            ) {
                for (start, end) in &sections {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, *start, *end, first, last);
                    course.course_type = ty;
                    course.credit = credit;
                    out.push(course);
                }
            }
        }
    }
    out
}

fn day_number(text: &str) -> Option<i32> {
    match text.chars().next()? {
        '一' => Some(1),
        '二' => Some(2),
        '三' => Some(3),
        '四' => Some(4),
        '五' => Some(5),
        '六' => Some(6),
        '日' | '天' => Some(7),
        _ => None,
    }
}

/// parseGrid(:80-110): 行内 td 列 = 星期; 首列节次/时间标签偏移 1。
fn parse_grid(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for row in c::element_select(table, "tr") {
        let columns = td_children(row);
        if columns.len() < 2 {
            continue;
        }
        let first_text = c::trim(&c::text(columns[0])).to_string();
        let first_day_index = if !sleepy_core::wakeup::compat::html::has_class(columns[0], "td")
            && (first_text.starts_with('第') || first_text == "节次" || first_text == "时间")
        {
            1usize
        } else {
            0
        };
        for (index, cell) in columns.iter().skip(first_day_index).enumerate() {
            let day = index as i32 + 1;
            if day > 7 {
                break;
            }
            if !sleepy_core::wakeup::compat::html::has_class(*cell, "td") {
                continue;
            }
            for block in children_elements(*cell)
                .into_iter()
                .filter(|e| e.value().name() == "div")
            {
                let parts: Vec<String> =
                    sleepy_core::wakeup::compat::html::whole_text_with_breaks(block)
                        .split('\n')
                        .map(c::trim)
                        .filter(|l| !c::is_blank(l))
                        .map(str::to_string)
                        .collect();
                if parts.len() != 4 {
                    continue;
                }
                let section = c::regex_find(r"\[(\d+)(?:-(\d+))?节?]", &parts[2]);
                let first_section = if parts[2]
                    .split_once('[')
                    .map(|(_, tail)| tail)
                    .unwrap_or("")
                    .starts_with("傍晚")
                {
                    9
                } else {
                    match &section {
                        Some((_, groups, _, _)) => match c::to_int(&groups[1]) {
                            Some(v) => v,
                            None => continue,
                        },
                        None => continue,
                    }
                };
                let last_section = match &section {
                    Some((_, groups, _, _)) if !groups[2].is_empty() => match c::to_int(&groups[2])
                    {
                        Some(v) => v,
                        None => continue,
                    },
                    _ => first_section,
                };
                if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first_section)
                    || !(first_section..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last_section)
                {
                    continue;
                }
                let week_text = parts[2].split('[').next().unwrap_or(&parts[2]).to_string();
                for (first, last, ty) in week_runs(&week_text, false, false) {
                    let mut course = Course::new(
                        &parts[0],
                        &parts[3],
                        &parts[1],
                        day,
                        first_section,
                        last_section,
                        first,
                        last,
                    );
                    course.course_type = ty;
                    out.push(course);
                }
            }
        }
    }
    out
}

/// weekRuns(:112-153): 单/双标记全局规则 + 局部 parity; 任一 token 失败整体空。
fn week_runs(
    spec: &str,
    singleton_is_explicit: bool,
    parity_applies_to_all: bool,
) -> Vec<(i32, i32, i32)> {
    let mut weeks: BTreeSet<i32> = BTreeSet::new();
    let mut clean: String = spec
        .replace('周', "")
        .replace('，', ",")
        .chars()
        .filter(|ch| !crate::script::grammar::kotlin_whitespace_char(*ch))
        .collect::<String>()
        .replace(['[', ']'], "");
    let mut global_parity = String::new();
    if clean
        .chars()
        .filter(|ch| *ch == '单' || *ch == '双')
        .count()
        == 1
    {
        let marker = clean
            .chars()
            .find(|ch| parity_applies_to_all && (*ch == '单' || *ch == '双'))
            .or_else(|| clean.chars().next().filter(|ch| *ch == '单' || *ch == '双'))
            .or_else(|| clean.chars().last().filter(|ch| *ch == '单' || *ch == '双'));
        if let Some(marker) = marker {
            clean = clean.replace(marker.to_string().as_str(), "");
            global_parity = marker.to_string();
        }
    }
    for part in clean.split(',') {
        let Some(m) = c::match_entire(r"(\d+)(?:-(\d+))?\s*(单|双)?", part) else {
            return Vec::new();
        };
        let Some(first) = c::to_int(&m[1]) else {
            return Vec::new();
        };
        let last = if m[2].is_empty() {
            first
        } else {
            match c::to_int(&m[2]) {
                Some(v) => v,
                None => return Vec::new(),
            }
        };
        let parity = if singleton_is_explicit && first == last {
            String::new()
        } else if m[3].is_empty() {
            global_parity.clone()
        } else {
            m[3].clone()
        };
        if !(1..=366).contains(&first) || !(first..=366).contains(&last) {
            return Vec::new();
        }
        for week in first..=last {
            if (parity == "单" && week % 2 == 0) || (parity == "双" && week % 2 == 1) {
                continue;
            }
            weeks.insert(week);
        }
    }
    if weeks.is_empty() {
        return Vec::new();
    }
    let ordered: Vec<i32> = weeks.into_iter().collect();
    let mut runs = Vec::new();
    let mut i = 0usize;
    while i < ordered.len() {
        let step = if i + 1 < ordered.len() && ordered[i + 1] - ordered[i] == 2 {
            2
        } else {
            1
        };
        let mut j = i;
        while j + 1 < ordered.len() && ordered[j + 1] - ordered[j] == step {
            j += 1;
        }
        let ty = if step == 2 {
            if ordered[i] % 2 == 1 {
                1
            } else {
                2
            }
        } else {
            0
        };
        runs.push((ordered[i], ordered[j], ty));
        i = j + 1;
    }
    runs
}
