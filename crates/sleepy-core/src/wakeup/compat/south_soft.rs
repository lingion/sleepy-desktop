//! WakeUpCompat.parseSouthSoft(JwWakeUpCompatParsers.kt:542-597)对位。
//! JwSouthSoftParser(:1384-1386): parseSouthSoft 空则回退父类 markers 链。

use std::sync::OnceLock;

use fancy_regex::Regex;
use serde_json::Value;

use super::course::JwCourse;
use super::grammar;
use super::helpers::{ascii_number_runs, distinct_courses, kotlin_is_blank, parse_json};
use super::html;
use super::orgjson;

pub fn parse_south_soft(source: &str) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    if let Some(body) = html::select_first(&doc, "#kb tbody") {
        let mut out = Vec::new();
        let mut unnumbered_rows = 0usize;
        for (row_index, row) in html::element_select(body, "tr").into_iter().enumerate() {
            let cells = html::children_tagged(row, &["td"]);
            if cells
                .first()
                .map(|c| html::text(*c).contains("无节次"))
                .unwrap_or(false)
            {
                unnumbered_rows += 1;
            }
            let node = row_index as i32 + 1 - unnumbered_rows as i32;
            if node < 1 {
                continue;
            }
            // 基线 for ((day, cell) in cells.withIndex()): day 即 0 基下标, 首列(day=0)被 1..7 闸跳过。
            for (day0, cell) in cells.into_iter().enumerate() {
                let day = day0 as i32;
                if !(1..=7).contains(&day) {
                    continue;
                }
                for block in html::element_select(cell, "div") {
                    // Kotlin split(Regex("(<[/]*((?!br).)*?> *)+")): 非 br 标签串切分。
                    static SPLIT: OnceLock<Regex> = OnceLock::new();
                    let split_re = SPLIT.get_or_init(|| grammar::regex(r"(<[/]*((?!br).)*?> *)+"));
                    let inner = html::inner_html(block);
                    // Jsoup Element.html() 默认 prettyPrint: 文本节点连续空白
                    // 折叠为单空格。scraper 保留源缩进换行时, 下列正则的 ` *`
                    // 吃不掉标签后的换行, 会留下空字段并让 teacher/room 错位;
                    // 先在 kb 块消费点折叠空白, 标签随后仍由 split 丢弃。
                    static PRETTY_WS: OnceLock<Regex> = OnceLock::new();
                    let pretty_ws = PRETTY_WS.get_or_init(|| grammar::regex(r"\s+"));
                    let inner = pretty_ws.replace_all(&inner, " ");
                    let fields: Vec<String> = split_re
                        .split(&inner)
                        .filter_map(Result::ok)
                        .map(html::parse_text)
                        .collect();
                    static WEEKS: OnceLock<Regex> = OnceLock::new();
                    let weeks_re = WEEKS.get_or_init(|| grammar::regex(r"(\d+)-(\d+)周"));
                    for (index, field) in fields.iter().enumerate() {
                        let Some(caps) = weeks_re.captures(field).ok().flatten() else {
                            continue;
                        };
                        let name_at = |offset: i32| -> String {
                            let idx = index as i32 + offset;
                            if idx < 0 {
                                return String::new();
                            }
                            let raw = fields.get(idx as usize).cloned().unwrap_or_default();
                            let head = raw.split("班级：").next().unwrap_or("");
                            let head = head.split("班级:").next().unwrap_or("");
                            grammar::kotlin_trim(head).to_string()
                        };
                        let name0 = name_at(-1);
                        let name_base = if kotlin_is_blank(&name0) {
                            name_at(-2)
                        } else {
                            name0
                        };
                        // substringAfter 缺省返回原串(无分隔符时整串保留)。
                        let after = match name_base.split_once("课程名称:") {
                            Some((_, tail)) => tail.to_string(),
                            None => name_base.clone(),
                        };
                        let name = grammar::kotlin_trim(
                            &after
                                .replace("||##", "")
                                .split("||")
                                .next()
                                .unwrap_or("")
                                .to_string(),
                        )
                        .to_string();
                        let teacher_raw = fields.get(index + 1).cloned().unwrap_or_default();
                        let teacher = grammar::kotlin_trim(
                            &teacher_raw.replace("(连续周)", "").replace("连续周", ""),
                        )
                        .to_string();
                        let room = fields.get(index + 2).cloned().unwrap_or_default();
                        let Some(from) =
                            grammar::java_parse_int(caps.get(1).map(|m| m.as_str()).unwrap_or(""))
                        else {
                            continue;
                        };
                        let Some(to) =
                            grammar::java_parse_int(caps.get(2).map(|m| m.as_str()).unwrap_or(""))
                        else {
                            continue;
                        };
                        if !kotlin_is_blank(&name) && from >= 1 && to >= from {
                            out.push(JwCourse::new(
                                &name, &room, &teacher, day, node, node, from, to,
                            ));
                        }
                    }
                }
            }
        }
        return distinct_courses(out);
    }
    let root = parse_json(source);
    let rows: Vec<Value> = match &root {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::Object(map)) => {
            match orgjson::opt_array(map, "value").or_else(|| orgjson::opt_array(map, "data")) {
                Some(items) => items.clone(),
                None => return Vec::new(),
            }
        }
        _ => return Vec::new(),
    };
    static KEY_RE: OnceLock<Regex> = OnceLock::new();
    let key_re = KEY_RE.get_or_init(|| grammar::regex(r"xq(\d+)_jc\d+"));
    static FIELD_RE: OnceLock<Regex> = OnceLock::new();
    let field_re = FIELD_RE.get_or_init(|| grammar::regex(r"\[(.*?)\]"));
    let mut out = Vec::new();
    for row in &rows {
        let Some(map) = row.as_object() else { continue };
        if orgjson::opt_string(map, "KEY") == "bz" {
            continue;
        }
        let Some(day) = key_re
            .captures(&orgjson::opt_string(map, "KEY"))
            .ok()
            .flatten()
            .and_then(|c| c.get(1))
            .and_then(|m| grammar::java_parse_int(m.as_str()))
        else {
            continue;
        };
        let sksj = orgjson::opt_string(map, "SKSJ");
        let fields: Vec<String> = field_re
            .captures_iter(&sksj)
            .filter_map(|c| c.ok())
            .map(|c| grammar::kotlin_trim(c.get(1).map(|m| m.as_str()).unwrap_or("")).to_string())
            .collect();
        if fields.len() < 5 {
            continue;
        }
        let nodes_owned: Vec<String> = fields[4]
            .replace('第', "")
            .replace('节', "")
            .split('-')
            .map(str::to_string)
            .collect();
        let Some(start) = nodes_owned.first().and_then(|s| grammar::java_parse_int(s)) else {
            continue;
        };
        let end = nodes_owned
            .get(1)
            .and_then(|s| grammar::java_parse_int(s))
            .unwrap_or(start);
        for token in fields[1].split(',') {
            let weeks: Vec<i32> = ascii_number_runs(token)
                .into_iter()
                .filter_map(grammar::java_parse_int)
                .collect();
            if weeks.is_empty() {
                continue;
            }
            let kcwzsm = orgjson::opt_string(map, "KCWZSM");
            let name = if kotlin_is_blank(&kcwzsm) {
                fields[0].clone()
            } else {
                kcwzsm
            };
            let course_type = if token.contains('单') {
                1
            } else if token.contains('双') {
                2
            } else {
                0
            };
            out.push(JwCourse {
                course_type,
                ..JwCourse::new(
                    &name,
                    &fields[3],
                    &fields[2],
                    day,
                    start,
                    end,
                    weeks[0],
                    weeks.get(1).copied().unwrap_or(weeks[0]),
                )
            });
        }
    }
    out
}

pub const MARKERS: [&str; 4] = [
    "studentTableVms",
    "studentTableVm",
    "activities",
    "south_soft",
];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_south_soft(source);
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}
