//! JwEcuplScriptParser.kt(b356e2349)对位 — classic 解码器的 timeActivities 分支闭环。
//! 直接源: sleepy-jw/src/ecupl/script.rs(jw-0 移植副本), details/java_parse_float
//! 取 ecupl/mod.rs 的 JwEcuplDetails 部分, 依赖换到本模块。
//! CourseTable 供给学期起点与 HHmm 矩阵; newActivity 携带十进制周位图;
//! addActivityByTime 槽位把 day/分钟绑到矩阵行。正则字面量逐字一致。

use std::collections::BTreeSet;

use chrono::NaiveDate;
use fancy_regex::Regex;
use indexmap::IndexMap;
use scraper::Html;

use super::course::JwCourse;
use super::grammar::{self, js_identifier, js_identifier_path};
use super::html;
use super::orgjson;
use super::script_source::{ScriptMatch, ScriptSource};

/// R5 — CourseTable 起始日 + 时间矩阵。
pub const RE_COURSE_TABLE: &str =
    r#"new\s+CourseTable\s*\(\s*['"]([-\d]+?)['"]\s*,\s*\[([\d\[\],\s]+)]\s*\)"#;

/// R6 — 时间矩阵 [start_HHmm, end_HHmm]
pub const RE_TIME_PAIR: &str = r"\[(\d+)\s*,\s*(\d+)]";

pub const RE_NEW_ACTIVITY_8: &str = r#"newActivity\(\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"[^"]*"\s*,\s*"([^"]*)"\s*,\s*"([\d-]+)"\s*,\s*(\d+)\s*\)\s*;?"#;

pub const RE_NEW_ACTIVITY: &str = RE_NEW_ACTIVITY_8;

pub fn hhmm(value: i32) -> Option<String> {
    if value < 0 || !(0..=23).contains(&(value / 100)) || !(0..=59).contains(&(value % 100)) {
        return None;
    }
    Some(format!("{:02}:{:02}", value / 100, value % 100))
}

struct Declared {
    semester: NaiveDate,
    periods: Vec<(i32, i32)>,
    script: ScriptSource,
}

/// `it.data()` 是原始脚本体(Jsoup DataNode), 非归一化 text。
fn script_data_nodes(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    html::select(&doc, "script")
        .into_iter()
        .map(|el| {
            el.children()
                .filter_map(|n| match n.value() {
                    scraper::node::Node::Text(t) => Some(t.text.to_string()),
                    _ => None,
                })
                .collect::<String>()
        })
        .collect()
}

fn declared_source(source: &str) -> Option<Declared> {
    if !grammar::kotlin_trim_start(source).starts_with('<') {
        return None;
    }
    let re = grammar::regex(RE_COURSE_TABLE);
    let script = script_data_nodes(source)
        .into_iter()
        .map(|data| ScriptSource::new(&data))
        .find(|script| !script.matches_regex(&re).is_empty())?;
    let table = script.matches_regex(&re).into_iter().next()?;
    let semester = NaiveDate::parse_from_str(table.group(1), "%Y-%m-%d").ok()?;
    // 基线 JwEcuplScriptParser.kt:49 runCatching { JSONArray("[${group}]") }.getOrNull()
    // = 安卓 API35 构造语义: 尾逗号等词法异常 → 整表回退(G9 切 android_next_value 词法)。
    let (rows, _) = orgjson::android_array_construct(&format!("[{}]", table.group(2)))?;
    if rows.is_empty() {
        return None;
    }
    let mut periods = Vec::new();
    for row in rows {
        let pair = match row {
            serde_json::Value::Array(items) if items.len() == 2 => items,
            _ => return None,
        };
        let start =
            grammar::java_parse_int(grammar::kotlin_trim(&orgjson::value_to_string(&pair[0])))?;
        let end =
            grammar::java_parse_int(grammar::kotlin_trim(&orgjson::value_to_string(&pair[1])))?;
        if start >= end || hhmm(start).is_none() || hhmm(end).is_none() {
            return None;
        }
        periods.push((start, end));
    }
    Some(Declared {
        semester,
        periods,
        script,
    })
}

pub fn generate(source: &str) -> Vec<JwCourse> {
    let mut out = Vec::new();
    let Some(declared) = declared_source(source) else {
        return out;
    };
    let Declared {
        semester,
        periods,
        script,
    } = declared;
    let starts: Vec<ScriptMatch> = script.matches(r"\bnewActivity\s*\(");
    let detail_map = details(source);
    let bound_prefix = format!(
        r"{}\s*=\s*(?:{}\s*\.\s*)?",
        js_identifier_path(),
        js_identifier_path()
    );
    let bound_re = Regex::new(&format!(r"\A(?:{})\z", grammar::java_s(&bound_prefix)))
        .expect("bound prefix regex");
    let declaration_re = format!(r"(?:var|let|const)\s+({})\s*;", js_identifier());
    // Kotlin code.matches(Regex(...)) = matchEntire; 双向锚定。
    let code_re = grammar::regex(r"\A(?:[A-Za-z0-9_.-]*\d[A-Za-z0-9_.-]*)\z");
    let assignments = script.assignments();
    for (i, m) in starts.iter().enumerate() {
        let start = m.range.start;
        let end = starts
            .get(i + 1)
            .map(|n| n.range.start)
            .unwrap_or(script.text_len());
        let Some((args, closing)) = script.arguments(m.range.end - 1) else {
            continue;
        };
        if args.len() != 8 {
            continue;
        }
        let Some(teacher_value) = script.string(&args[1]) else {
            continue;
        };
        let Some(name_value) = script.string(&args[3]) else {
            continue;
        };
        let Some(room_value) = script.string(&args[5]) else {
            continue;
        };
        let Some(date_value) = script.string(&args[6]) else {
            continue;
        };
        let bound = assignments
            .iter()
            .rev()
            .find(|a| {
                a.start < start
                    && bound_re
                        .is_match(&script.text_slice(a.start..start))
                        .unwrap_or(false)
            })
            .map(|a| a.target.clone())
            .or_else(|| {
                script
                    .matches(&declaration_re)
                    .into_iter()
                    .rev()
                    .find(|d| d.range.start < start)
                    .map(|d| d.group(1).to_string())
            });
        let Some(bound) = bound else { continue };
        let slot = grammar::regex(&format!(
            r"\baddActivityByTime\s*\(\s*{}\s*,\s*(\d)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)\s*;?",
            grammar::regex_escape(&bound)
        ));
        let Ok(date) = NaiveDate::parse_from_str(&date_value, "%Y-%m-%d") else {
            continue;
        };
        let Some(bitmap) = grammar::java_parse_long(&args[7]) else {
            continue;
        };
        let days = (date - semester).num_days();
        let offset = days.div_euclid(7) as i32;
        let weeks: Vec<i32> = (0..64)
            .filter(|bit| bitmap & (1i64 << bit) != 0)
            .map(|bit| bit + offset)
            .collect();
        if weeks.is_empty() || weeks.iter().any(|w| !(1..=64).contains(w)) {
            continue;
        }
        let raw_name = grammar::kotlin_trim(&name_value).to_string();
        let code = raw_name
            .rsplit_once('(')
            .map(|(_, tail)| tail.strip_suffix(')').unwrap_or(tail).to_string())
            .unwrap_or_default();
        let detail = detail_map.get(&code);
        let name = match detail {
            Some(d) => d.name.clone(),
            None => {
                if raw_name.ends_with(')') && code_re.is_match(&code).unwrap_or(false) {
                    grammar::kotlin_trim(raw_name.rsplit_once('(').map(|(h, _)| h).unwrap_or(""))
                        .to_string()
                } else {
                    raw_name.clone()
                }
            }
        };
        let raw_teacher = grammar::kotlin_trim(&teacher_value).to_string();
        let teacher = match detail {
            None => raw_teacher.clone(),
            Some(d) => {
                if grammar::kotlin_trim(&d.teacher).is_empty() || raw_teacher == d.teacher {
                    raw_teacher.clone()
                } else if grammar::kotlin_trim(&raw_teacher).is_empty() {
                    d.teacher.clone()
                } else {
                    format!("{raw_teacher} ({})", d.teacher)
                }
            }
        };
        let location_note = detail
            .map(|d| d.note.clone())
            .filter(|note| note.contains("地点"));
        let room = format!(
            "{}{}",
            grammar::kotlin_trim(&room_value),
            location_note
                .as_ref()
                .map(|n| format!(" ({n})"))
                .unwrap_or_default()
        );
        if grammar::kotlin_trim(&name).is_empty() {
            continue;
        }
        for slot_match in script.matches_regex(&slot) {
            if !(closing + 1..end).contains(&slot_match.range.start) {
                continue;
            }
            let day = slot_match.group(1).parse::<i32>().expect("single digit");
            let Some(start_minute) = grammar::java_parse_int(slot_match.group(2)) else {
                continue;
            };
            let Some(end_minute) = grammar::java_parse_int(slot_match.group(3)) else {
                continue;
            };
            let start_node = periods
                .iter()
                .position(|p| p.0 == start_minute)
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            let end_node = periods
                .iter()
                .position(|p| p.1 == end_minute)
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            if !(1..=7).contains(&day) || start_node <= 0 || end_node < start_node {
                continue;
            }
            for (first, last, parity) in compact_weeks(&weeks) {
                out.push(JwCourse {
                    course_type: parity,
                    start_time: hhmm(start_minute).unwrap_or_default(),
                    end_time: hhmm(end_minute).unwrap_or_default(),
                    credit: detail.map(|d| d.credit).unwrap_or(0.0),
                    note: if location_note.is_none() {
                        detail.map(|d| d.note.clone()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    ..JwCourse::new(
                        &name, &room, &teacher, day, start_node, end_node, first, last,
                    )
                });
            }
        }
    }
    out
}

fn compact_weeks(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    let mut pending: BTreeSet<i32> = weeks.iter().copied().collect();
    let mut result = Vec::new();
    while let Some(&first) = pending.iter().next() {
        let step = if pending.contains(&(first + 1)) {
            1
        } else if pending.contains(&(first + 2)) {
            2
        } else {
            1
        };
        let mut last = first;
        while pending.contains(&(last + step)) {
            last += step;
        }
        let mut week = first;
        while week <= last {
            pending.remove(&week);
            week += step;
        }
        let parity = if step == 2 {
            if first % 2 == 1 {
                1
            } else {
                2
            }
        } else {
            0
        };
        result.push((first, last, parity));
    }
    result
}

// ---------------------------------------------------------------------------
// JwEcuplDetails.kt — 课程序号键控明细行, 后表覆盖前表(buildMap.put)。
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub name: String,
    pub teacher: String,
    pub credit: f32,
    pub note: String,
}

pub fn details(source: &str) -> IndexMap<String, Details> {
    let doc = Html::parse_document(source);
    let mut out: IndexMap<String, Details> = IndexMap::new();
    for table in html::select(&doc, "table.listTable") {
        let rows = html::element_select(table, "tr");
        let headers: Vec<String> = rows
            .first()
            .map(|row| {
                html::element_select(*row, "td,th")
                    .into_iter()
                    .map(|c| grammar::kotlin_trim(&html::text(c)).to_string())
                    .collect()
            })
            .unwrap_or_default();
        let code = headers
            .iter()
            .position(|h| h == "课程序号")
            .map(|p| p as i32)
            .unwrap_or(-1);
        let name = headers
            .iter()
            .position(|h| h == "课程名称" || h == "课程名")
            .map(|p| p as i32)
            .unwrap_or(-1);
        let teacher = headers
            .iter()
            .position(|h| h == "教师")
            .map(|p| p as i32)
            .unwrap_or(-1);
        let credit = headers
            .iter()
            .position(|h| h == "学分")
            .map(|p| p as i32)
            .unwrap_or(-1);
        let note = headers
            .iter()
            .position(|h| h == "备注")
            .map(|p| p as i32)
            .unwrap_or(-1);
        if [code, name, teacher, credit, note].iter().any(|&i| i < 0) {
            continue;
        }
        let max_index = *[code, name, teacher, credit, note].iter().max().unwrap() as usize;
        for row in rows.iter().skip(1) {
            let cells = html::element_select(*row, "td");
            if cells.len() <= max_index {
                continue;
            }
            let id = grammar::kotlin_trim(&html::text(cells[code as usize])).to_string();
            if grammar::kotlin_trim(&id).is_empty() {
                continue;
            }
            let credit_text = grammar::kotlin_trim(&html::text(cells[credit as usize])).to_string();
            let parsed = java_parse_float(&credit_text);
            let credit_value = parsed.filter(|v| v.is_finite()).unwrap_or(0.0);
            out.insert(
                id,
                Details {
                    name: grammar::kotlin_trim(&html::text(cells[name as usize])).to_string(),
                    teacher: grammar::kotlin_trim(&html::text(cells[teacher as usize])).to_string(),
                    credit: credit_value,
                    note: grammar::kotlin_trim(&html::text(cells[note as usize])).to_string(),
                },
            );
        }
    }
    out
}

/// Kotlin String.toFloatOrNull() = Java Float.parseFloat 接受面。
/// 消费侧全部 isFinite 闸 + 简单十进制文本, 十六进制浮点回落 None。
pub fn java_parse_float(s: &str) -> Option<f32> {
    let t = grammar::java_trim(s);
    if t.is_empty() {
        return None;
    }
    let body = match t.chars().last() {
        Some('f' | 'F' | 'd' | 'D') => &t[..t.len() - 1],
        _ => t,
    };
    if body.is_empty() {
        return None;
    }
    let (sign, unsigned) = match body.as_bytes()[0] {
        b'+' => (1.0, &body[1..]),
        b'-' => (-1.0, &body[1..]),
        _ => (1.0, body),
    };
    match unsigned {
        "NaN" => return Some(f32::NAN * sign),
        "Infinity" => return Some(f32::INFINITY * sign),
        _ => {}
    }
    if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        return None;
    }
    let valid = {
        let b = unsigned.as_bytes();
        let mut i = 0;
        let mut digits_before = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits_before += 1;
        }
        let mut digits_after = 0;
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
                digits_after += 1;
            }
        }
        if digits_before + digits_after == 0 {
            false
        } else {
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                    i += 1;
                }
                let start = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
            }
            i == b.len()
        }
    };
    if !valid {
        return None;
    }
    // Java Float.parseFloat 全串一次解析: body 仍含前导符号, parse 自带符号,
    // 再乘 sign 会把负数翻正。NaN/Infinity 分支在上面已按 sign 处理(-NaN 无符号概念,
    // -Infinity 为负无穷), 此处不得重复乘。
    body.parse::<f32>().ok()
}
