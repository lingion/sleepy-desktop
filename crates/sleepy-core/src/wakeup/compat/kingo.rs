//! 新青果 super 2026-10 — JwWakeUpCompatParsers.kt:600-852 + JwKingoParser(:1342-1366)对位。
//! HTML 三链降级(#mytable → thead format two → #kbDiv), 失败文案逐字;
//! generate 三级降级: superHtml → classic TaskActivity → 父类 markers 链。
//! 基线全失败聚合抛 IllegalStateException; Rust 侧保持 total 返回空列表,
//! 错误文案仍写入 errors 输出(偏差记录)。

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::ElementRef;

use super::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use super::classic;
use super::course::JwCourse;
use super::grammar::{self, java_parse_int, kotlin_trim};
use super::helpers::{extract_day, kotlin_is_blank};
use super::html;

/// JwKingoParser markers(:1342, setOf 保序)。
pub const MARKERS: [&str; 8] = [
    "kingosoft",
    "courseTableForStd",
    "courseTableStudent",
    "new TaskActivity",
    "CourseTableForStd",
    "ScheduleTaskBean",
    "xkinfo",
    "kbDiv",
];

/// JwKingoParser.confidence(:1343-1349)。
pub fn confidence(source: &str) -> i32 {
    static DAY_RE: OnceLock<Regex> = OnceLock::new();
    let day_re = DAY_RE.get_or_init(|| grammar::regex(r"(?:星期|周)[一二三四五六日天1-7]"));
    if source.contains("id=\"kbDiv\"") || source.contains("id='kbDiv'") {
        95
    } else if source.contains("<thead")
        && source.contains("课程")
        && source.contains("节次")
        && day_re.is_match(source).unwrap_or(false)
    {
        93
    } else if source.contains("id=\"mytable\"") || source.contains("id='mytable'") {
        91
    } else {
        super::confidence(source, &MARKERS)
    }
}

/// JwKingoParser.generateCourseList(:1350-1366) — 三级降级。
/// 基线全失败抛 IllegalStateException; core 保持 total 返回空, 错误文案经
/// generate_with_errors 出口暴露(jw-3 registry 诊断接线消费)。
pub fn generate(source: &str) -> Vec<JwCourse> {
    generate_with_errors(source).0
}

/// 全链失败时基线 IllegalStateException 的 message 逐字对位(:1363-1365)。
pub fn failure_message(errors: &[String]) -> String {
    format!(
        "JwKingoParser (新青果 super 2026-10) 全链降级失败:\n{}",
        errors.join("\n")
    )
}

/// generate + 失败聚合文案通道: (courses, errors)。
/// 成功路径 errors 为空; 全链为空时 errors 按基线顺序 =
/// 三链诊断 + "Classic EAMS TaskActivity 回退解析为空" + "父类 WakeUpMarkerParser 链 (markers 命中回退) 解析为空"。
pub fn generate_with_errors(source: &str) -> (Vec<JwCourse>, Vec<String>) {
    let mut errors = Vec::new();
    let super_html = parse_kingo_super_html(source, &mut errors);
    if !super_html.is_empty() {
        return (super_html, Vec::new());
    }
    let task_activity = classic::generate(source);
    if !task_activity.is_empty() {
        return (task_activity, Vec::new());
    }
    let parent = super::parse(source, &MARKERS, false);
    if !parent.is_empty() {
        return (parent, Vec::new());
    }
    errors.push("Classic EAMS TaskActivity 回退解析为空".to_string());
    errors.push("父类 WakeUpMarkerParser 链 (markers 命中回退) 解析为空".to_string());
    // 基线在此抛 IllegalStateException(failure_message(errors));
    // core 保持 total 返回空, 文案由调用方经 failure_message 重建。
    (Vec::new(), errors)
}

/// Kotlin substringBefore(默认返回原串)。
fn sb(text: &str, delim: char) -> &str {
    text.split(delim).next().unwrap_or(text)
}

/// Kotlin substringAfter(delimiter) 单参: 未命中返回原串(missingDelimiterValue = this)。
/// 基线消费点: chain2 name/teacher 列 `substringAfter(']')`(:781/:798)。
fn sa(text: &str, delim: char) -> &str {
    text.split_once(delim).map(|(_, tail)| tail).unwrap_or(text)
}

/// Kotlin substringAfter(delimiter, missingDelimiterValue): 缺省值由调用方显式给出。
/// 基线消费点: chain1 node/teacher-week(:747/:751)、chain2 node/weeks(:784/:785) 均为双参 ""。
fn sa_or<'a>(text: &'a str, delim: char, missing: &'a str) -> &'a str {
    text.split_once(delim)
        .map(|(_, tail)| tail)
        .unwrap_or(missing)
}

fn is_day_header(text: &str, day: i32) -> bool {
    let t = kotlin_trim(text);
    if t.chars().count() > 3 {
        return false;
    }
    let name = match day {
        1 => "一",
        2 => "二",
        3 => "三",
        4 => "四",
        5 => "五",
        6 => "六",
        7 => "日",
        _ => return false,
    };
    t == name
        || (day == 7 && t == "天")
        || t.contains(&format!("星期{name}"))
        || (day == 7 && t.contains("星期天"))
        || t.contains(&format!("周{name}"))
        || (day == 7 && t.contains("周天"))
        || t.contains(&format!("星期{day}"))
        || t.contains(&format!("周{day}"))
}

/// emit 内 nodes(:604-613)。
fn nodes(text: &str) -> Option<(i32, i32)> {
    if kotlin_trim(text) == "傍晚" {
        return Some((9, 9));
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re =
        RE.get_or_init(|| grammar::match_entire(r"^\s*(\d+)(?:\s*[-~至]\s*(\d+))?\s*(?:节)?\s*$"));
    let caps = re.captures(text).ok().flatten()?;
    let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
    let first = java_parse_int(g(1))?;
    let last = if kotlin_is_blank(g(2)) {
        first
    } else {
        java_parse_int(g(2))?
    };
    if (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
        && (first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last)
    {
        Some((first, last))
    } else {
        None
    }
}

/// emit(:614-659) — 严格周次文法, 任一 token 失败整条作废(非局部 return)。
fn emit(
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    node_text: &str,
    weeks_text: &str,
    credit: f32,
) -> Vec<JwCourse> {
    let Some((start, end)) = nodes(node_text) else {
        return Vec::new();
    };
    if kotlin_is_blank(name) || !(1..=7).contains(&day) {
        return Vec::new();
    }
    static WEEK: OnceLock<Regex> = OnceLock::new();
    let week_re = WEEK.get_or_init(|| {
        grammar::match_entire(
            r"^([0-9]+)(?:[-~至]([0-9]+))?周?(?:[\(（]([单双])[）\)]|([单双])周?)?$",
        )
    });
    let raw_tokens: Vec<String> = weeks_text
        .split([',', '，', ';', '；'])
        .map(|t| {
            t.chars()
                .filter(|c| !grammar::kotlin_whitespace_char(*c))
                .collect()
        })
        .collect();
    let parity_of = |caps: &fancy_regex::Captures| -> String {
        let g3 = caps.get(3).map(|m| m.as_str()).unwrap_or("");
        let g4 = caps.get(4).map(|m| m.as_str()).unwrap_or("");
        if !g3.is_empty() {
            g3.to_string()
        } else {
            g4.to_string()
        }
    };
    let trailing_parity = if weeks_text
        .chars()
        .filter(|c| *c == '单' || *c == '双')
        .count()
        == 1
    {
        raw_tokens
            .last()
            .and_then(|last| week_re.captures(last).ok().flatten())
            .map(|m| parity_of(&m))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let mut weeks: Vec<(i32, i32, i32)> = Vec::new();
    for clean in &raw_tokens {
        let Some(caps) = week_re.captures(clean).ok().flatten() else {
            return Vec::new();
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let Some(first) = java_parse_int(g(1)) else {
            return Vec::new();
        };
        let last = if kotlin_is_blank(g(2)) {
            first
        } else {
            match java_parse_int(g(2)) {
                Some(v) => v,
                None => return Vec::new(),
            }
        };
        if !(1..=366).contains(&first) || !(first..=366).contains(&last) {
            return Vec::new();
        }
        let mut parity = parity_of(&caps);
        if parity.is_empty() {
            parity = trailing_parity.clone();
        }
        let course_type = match parity.as_str() {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        if (first..=last).any(|w| course_type == 0 || w % 2 == course_type % 2) {
            weeks.push((first, last, course_type));
        }
    }
    let mut expanded: Vec<i32> = Vec::new();
    for &(from, to, course_type) in &weeks {
        for w in from..=to {
            if course_type == 0 || w % 2 == course_type % 2 {
                expanded.push(w);
            }
        }
    }
    let distinct_len = {
        let mut s = expanded.clone();
        s.sort_unstable();
        s.dedup();
        s.len()
    };
    let normalized: Vec<(i32, i32, i32)> = if expanded.len() == distinct_len {
        weeks
    } else {
        let mut ordered = expanded;
        ordered.sort_unstable();
        ordered.dedup();
        let mut out = Vec::new();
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
            let parity = if step == 1 {
                0
            } else if ordered[i] % 2 == 1 {
                1
            } else {
                2
            };
            out.push((ordered[i], ordered[j], parity));
            i = j + 1;
        }
        out
    };
    normalized
        .into_iter()
        .map(|(from, to, course_type)| JwCourse {
            course_type,
            credit,
            ..JwCourse::new(name, room, teacher, day, start, end, from, to)
        })
        .collect()
}

/// cells.getOrNull(index): Kotlin 负下标返回 null。
fn cell_at<'a>(cells: &[ElementRef<'a>], index: i32) -> Option<ElementRef<'a>> {
    if index < 0 {
        None
    } else {
        cells.get(index as usize).copied()
    }
}

pub fn parse_kingo_super_html(source: &str, errors: &mut Vec<String>) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);

    // ---- chain 1: #mytable(:661-766) ----
    static GUTTER_RE: OnceLock<Regex> = OnceLock::new();
    let gutter_re = GUTTER_RE.get_or_init(|| grammar::match_entire(r"第?\d+(?:[-~至]\d+)?节"));
    static BRACKET_RE: OnceLock<Regex> = OnceLock::new();
    let bracket_re = BRACKET_RE.get_or_init(|| grammar::regex(r"\[\s*(?:\d+|傍晚)"));
    static NBSP_RUN: OnceLock<Regex> = OnceLock::new();
    let nbsp_run = NBSP_RUN.get_or_init(|| grammar::regex(r"(?i)(?:&nbsp;)+"));
    static BR_RE: OnceLock<Regex> = OnceLock::new();
    let br_re = BR_RE.get_or_init(|| grammar::regex(r"(?i)<br\s*/?>"));
    let mut my_table: Vec<JwCourse> = Vec::new();
    for table in html::select(&doc, "#mytable") {
        let rows: Vec<ElementRef> = html::element_select(table, "tr")
            .into_iter()
            .filter(|row| {
                html::parents(*row)
                    .into_iter()
                    .find(|p| p.value().name() == "table")
                    .map(|p| p.id() == table.id())
                    .unwrap_or(false)
            })
            .collect();
        let mut grid: Vec<BTreeMap<usize, ElementRef>> = vec![BTreeMap::new(); rows.len()];
        for (row_index, row) in rows.iter().enumerate() {
            let mut column = 0usize;
            for cell in html::children_tagged(*row, &["td", "th"]) {
                while grid[row_index].contains_key(&column) {
                    column += 1;
                }
                let row_span = java_parse_int(&html::attr(cell, "rowspan"))
                    .unwrap_or(1)
                    .clamp(1, (rows.len() - row_index) as i32)
                    as usize;
                let col_span = java_parse_int(&html::attr(cell, "colspan"))
                    .unwrap_or(1)
                    .clamp(1, 1000) as usize;
                for grid_row in grid.iter_mut().skip(row_index).take(row_span) {
                    for c in column..column + col_span {
                        grid_row.insert(c, cell);
                    }
                }
                column += col_span;
            }
        }
        let day_columns: BTreeMap<usize, i32> = grid
            .iter()
            .find_map(|row| {
                let mut map = BTreeMap::new();
                for (&column, cell) in row {
                    let text = kotlin_trim(&html::text(*cell)).to_string();
                    if let Some(day) =
                        (1..=7).find(|&day| is_day_header(&text, day) && text.chars().count() <= 3)
                    {
                        map.insert(column, day);
                    }
                }
                if map.len() >= 2 {
                    Some(map)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let mut visited: HashSet<ego_tree::NodeId> = HashSet::new();
        for (row_index, row) in rows.iter().enumerate() {
            if html::has_class(*row, "H") {
                continue;
            }
            if !html::element_select(*row, "th").is_empty()
                || html::children(*row)
                    .iter()
                    .any(|c| is_day_header(&html::text(*c), 1))
            {
                continue;
            }
            let all_cells = html::children_tagged(*row, &["td"]);
            if all_cells.is_empty() {
                continue;
            }
            for (&column, cell) in &grid[row_index] {
                if !visited.insert(cell.id()) {
                    continue;
                }
                let day = if !day_columns.is_empty() {
                    match day_columns.get(&column) {
                        Some(&d) => d,
                        None => continue,
                    }
                } else {
                    let gutters = grid[row_index]
                        .iter()
                        .take_while(|(_, leading)| {
                            let trimmed = kotlin_trim(&html::text(**leading)).to_string();
                            !html::has_class(**leading, "td")
                                && (["节次", "时间", "时段", "上午", "下午", "晚上"]
                                    .contains(&trimmed.as_str())
                                    || gutter_re.is_match(&trimmed).unwrap_or(false))
                        })
                        .count();
                    column as i32 - gutters as i32 + 1
                };
                if !(1..=7).contains(&day) {
                    continue;
                }
                let mut compact = false;
                let div_blocks = html::children_tagged(*cell, &["div"]);
                let blocks: Vec<ElementRef> = if !div_blocks.is_empty() {
                    div_blocks
                } else if bracket_re.is_match(&html::text(*cell)).unwrap_or(false) {
                    vec![*cell]
                } else {
                    Vec::new()
                };
                for block in blocks {
                    if html::has_class(block, "div1") {
                        let inner = html::inner_html(block);
                        compact = inner.contains("xkinfo") && inner.contains("&nbsp;");
                        continue;
                    }
                    let inner = html::inner_html(block);
                    let block_html = if compact {
                        nbsp_run.replace_all(&inner, "<br>").to_string()
                    } else {
                        inner
                    };
                    let lines: Vec<String> = br_re
                        .split(&block_html)
                        .filter_map(Result::ok)
                        .map(html::parse_text)
                        .filter(|l| !l.is_empty())
                        .collect();
                    let timing_idx = lines.iter().position(|line| {
                        line.contains('[')
                            && line.contains(']')
                            && bracket_re.is_match(line).unwrap_or(false)
                    });
                    let Some(timing_idx) = timing_idx else {
                        continue;
                    };
                    let name = lines.first().cloned().unwrap_or_default();
                    let detail = &lines[timing_idx];
                    let before_bracket = kotlin_trim(sb(detail, '[')).to_string();
                    let node_text = kotlin_trim(sb(sa_or(detail, '[', ""), ']')).to_string();
                    let compact_mode = compact
                        || (timing_idx == 1
                            && before_bracket.contains(' ')
                            && !before_bracket.contains(',')
                            && !before_bracket.contains('，'));
                    let (teacher, week_text) = if compact_mode && before_bracket.contains(' ') {
                        (
                            kotlin_trim(sb(detail, ' ')).to_string(),
                            kotlin_trim(sb(sa_or(detail, ' ', ""), '[')).to_string(),
                        )
                    } else {
                        // 基线 lines.subList(1, timingIdx): timingIdx==0 时抛异常, total 化跳过该块。
                        if timing_idx < 1 {
                            continue;
                        }
                        (
                            kotlin_trim(&lines[1..timing_idx].join(" ")).to_string(),
                            before_bracket.clone(),
                        )
                    };
                    let room = kotlin_trim(&lines[timing_idx + 1..].join(" ")).to_string();
                    if !name.is_empty() && !week_text.is_empty() && !node_text.is_empty() {
                        my_table.extend(emit(
                            &name, &teacher, &room, day, &node_text, &week_text, 0.0,
                        ));
                    }
                }
            }
        }
    }
    if !my_table.is_empty() {
        return my_table;
    }
    errors.push("chain1 #mytable: no valid weekday cell".to_string());

    // ---- chain 2: thead format two(:768-804) ----
    let mut format_two: Vec<JwCourse> = Vec::new();
    for table in html::select(&doc, "table") {
        let Some(header_row) = html::element_select_first(table, "thead tr") else {
            continue;
        };
        let headers: Vec<String> = html::element_select(header_row, "th,td")
            .into_iter()
            .map(|c| kotlin_trim(&html::text(c)).to_string())
            .collect();
        let index_of = |pred: &dyn Fn(&str) -> bool| -> i32 {
            headers
                .iter()
                .position(|h| pred(h))
                .map(|p| p as i32)
                .unwrap_or(-1)
        };
        let name_index = index_of(&|h| h == "课程");
        let node_index = index_of(&|h| h.contains("节次"));
        if name_index < 0 || node_index < 0 {
            continue;
        }
        let teacher_index = index_of(&|h| h.contains("教师"));
        let room_index = index_of(&|h| h.contains("地点"));
        let weeks_index = index_of(&|h| h.contains("周次"));
        let parity_index = index_of(&|h| h.contains("单双周"));
        let credit_index = index_of(&|h| h == "学分");
        for row in html::element_select(table, "tbody tr") {
            let cells = html::children(row);
            let name = cell_at(&cells, name_index)
                .map(|c| kotlin_trim(sa(&html::text(c), ']')).to_string())
                .unwrap_or_default();
            let timing = cell_at(&cells, node_index)
                .map(|c| kotlin_trim(&html::text(c)).to_string())
                .unwrap_or_default();
            let Some(day) = extract_day(sb(&timing, '[')) else {
                continue;
            };
            let node_text = sb(sa_or(&timing, '[', ""), ']').to_string();
            let weeks = if weeks_index >= 0 {
                cell_at(&cells, weeks_index)
                    .map(|c| html::text(c))
                    .unwrap_or_default()
            } else {
                sb(sa_or(&timing, '(', ""), '周').to_string()
            };
            let parity_text = cell_at(&cells, parity_index)
                .map(|c| html::text(c))
                .unwrap_or_default();
            let parity = if parity_text.contains('单') {
                "单"
            } else if parity_text.contains('双') {
                "双"
            } else {
                ""
            };
            let credit = cell_at(&cells, credit_index)
                .and_then(|c| super::ecupl_script::java_parse_float(kotlin_trim(&html::text(c))))
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0);
            let typed_weeks = weeks
                .replace('，', ",")
                .split(',')
                .map(|part| {
                    let t = kotlin_trim(part);
                    if t.contains('单') || t.contains('双') || parity.is_empty() {
                        t.to_string()
                    } else {
                        format!("{t}{parity}")
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            let teacher = cell_at(&cells, teacher_index)
                .map(|c| sa(&html::text(c), ']').to_string())
                .unwrap_or_default();
            let room = cell_at(&cells, room_index)
                .map(|c| html::text(c))
                .unwrap_or_default();
            format_two.extend(emit(
                &name,
                &teacher,
                &room,
                day,
                &node_text,
                &typed_weeks,
                credit,
            ));
        }
    }
    if !format_two.is_empty() {
        return format_two;
    }
    errors.push("chain2 thead: no valid course row".to_string());

    // ---- chain 3: #kbDiv(:806-844) ----
    static ENTRY_RE: OnceLock<Regex> = OnceLock::new();
    let entry_re =
        ENTRY_RE.get_or_init(|| grammar::regex(r"(.+?)[(（](\d[^()（）]*)[)）](?!\s*[(（]\d)"));
    static SPACE_RE: OnceLock<Regex> = OnceLock::new();
    let space_re = SPACE_RE.get_or_init(|| grammar::regex(r"\s+"));
    let mut kb_div: Vec<JwCourse> = Vec::new();
    let add_kb_div_entry =
        |name: &str, detail: &str, day: i32, section: i32, out: &mut Vec<JwCourse>| {
            let parts: Vec<&str> = space_re
                .split(detail)
                .filter_map(Result::ok)
                .filter(|p| !kotlin_is_blank(p))
                .collect();
            if kotlin_is_blank(name) || parts.is_empty() {
                return;
            }
            let room = if parts.len() > 1 {
                parts[parts.len() - 1]
            } else {
                ""
            };
            out.extend(emit(
                name,
                "",
                room,
                day,
                &section.to_string(),
                parts[0],
                0.0,
            ));
        };
    for table in html::select(&doc, "#kbDiv") {
        let bodies = html::element_select(table, "tbody");
        let Some(body) = bodies.last().copied() else {
            continue;
        };
        let data_rows: Vec<ElementRef> = html::element_select(body, "tr")
            .into_iter()
            .filter(|row| {
                html::element_select(*row, "th").is_empty() && !html::text(*row).contains("星期一")
            })
            .collect();
        for (row_index, row) in data_rows.iter().enumerate() {
            let all_cells = html::element_select(*row, "td");
            let cells = &all_cells[all_cells.len().saturating_sub(7)..];
            for (day_index, cell) in cells.iter().enumerate() {
                let whole = html::whole_text_with_breaks(*cell);
                for line in whole
                    .split('\n')
                    .map(kotlin_trim)
                    .filter(|l| !kotlin_is_blank(l))
                {
                    let entries: Vec<(String, String)> = entry_re
                        .captures_iter(line)
                        .filter_map(|c| c.ok())
                        .map(|c| {
                            (
                                kotlin_trim(c.get(1).map(|m| m.as_str()).unwrap_or("")).to_string(),
                                kotlin_trim(c.get(2).map(|m| m.as_str()).unwrap_or("")).to_string(),
                            )
                        })
                        .collect();
                    if !entries.is_empty() {
                        for (name, detail) in entries {
                            add_kb_div_entry(
                                &name,
                                &detail,
                                day_index as i32 + 1,
                                row_index as i32 + 1,
                                &mut kb_div,
                            );
                        }
                    } else {
                        // substringBeforeLast/AfterLast: 无 '(' 时分别返回原串/缺省空串。
                        let name =
                            kotlin_trim(line.rsplit_once('(').map(|(h, _)| h).unwrap_or(line))
                                .to_string();
                        let detail = line
                            .rsplit_once('(')
                            .map(|(_, tail)| sb(tail, ')'))
                            .unwrap_or("");
                        add_kb_div_entry(
                            &name,
                            detail,
                            day_index as i32 + 1,
                            row_index as i32 + 1,
                            &mut kb_div,
                        );
                    }
                }
            }
        }
    }
    if !kb_div.is_empty() {
        return kb_div;
    }
    errors.push("chain3 #kbDiv: no valid timetable cell".to_string());
    Vec::new()
}
