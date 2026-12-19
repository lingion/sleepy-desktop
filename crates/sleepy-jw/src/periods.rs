//! Source-declared period defaults for the editable import confirmation
//! screen. Kotlin parity: JwSourcePeriods.kt + JwUndergradCSourcePeriods.kt +
//! JwPostgradSourcePeriods.kt + JwAhuParser.JwAhuSourcePeriods +
//! JwEcuplSourcePeriods.kt + JwNwpuPostSourceMetadata.periods +
//! JwSuesParser.periods + JwUndergradBHtmlParser.shuPeriods +
//! JwUndergradClockParser.shsmuPeriods (b356e2349).
//! Authenticated captured periods always take precedence.

use chrono::{Datelike, NaiveDate};
use indexmap::IndexMap;
use scraper::Html;
use serde_json::Value;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::ecupl;
use crate::html;
use crate::orgjson;
use crate::script::grammar;

pub type Row = (i32, String, String);

/// JwSourcePeriods.confirmationRows — keep the complete source timetable even
/// when the current courses use fewer periods. Later duplicates win
/// (associate), rows print in node order, holes stay editable-but-empty.
pub fn confirmation_rows(course_max_node: i32, source_periods: &[Row]) -> Vec<Row> {
    let mut period_map: IndexMap<i32, (String, String)> = IndexMap::new();
    for (node, start, end) in source_periods {
        period_map.insert(*node, (start.clone(), end.clone()));
    }
    let max_node = course_max_node.max(source_periods.iter().map(|r| r.0).max().unwrap_or(0));
    (1..=max_node)
        .map(|node| match period_map.get(&node) {
            Some((start, end)) => (node, start.clone(), end.clone()),
            None => (node, String::new(), String::new()),
        })
        .collect()
}

pub fn resolve(source: &str, ty: Option<&str>, school_name: &str, captured: &[Row]) -> Vec<Row> {
    resolve_at(source, ty, school_name, captured, crate::clock::today())
}

/// `month` in the Kotlin original comes from LocalDate.now(AppClock); tests
/// inject a fixed date, production reads the business clock.
pub fn resolve_at(
    source: &str,
    ty: Option<&str>,
    school_name: &str,
    captured: &[Row],
    today: NaiveDate,
) -> Vec<Row> {
    if !captured.is_empty() {
        return captured.to_vec();
    }
    let ty = ty.unwrap_or("");
    if ty == "eams5" && school_name.contains("安徽大学") {
        return ahu_resolve(source);
    }
    if matches!(
        ty,
        "ecupl_script" | "ecupl" | "ecupl_super" | "classic_eams"
    ) {
        let annual_selected = matches!(ty, "ecupl" | "ecupl_super")
            && ecupl::annual_has_data(source)
            && ecupl::re_list_table_contains(source)
            && !ecupl::annual_generate(source).is_empty();
        if !annual_selected {
            let script_periods = ecupl::script_source_periods(source);
            if !script_periods.is_empty() {
                return script_periods;
            }
        }
    }
    if matches!(ty, "ecupl" | "ecupl_super") {
        return ecupl_annual_periods(source);
    }
    if ty == "nwpu_post" {
        return nwpu_post_periods(source, today.month() as i32);
    }
    if ty == "sues" {
        return clock_rows(&SUES_PERIODS);
    }
    if ty == "shu2024" {
        return clock_rows(&SHU_PERIODS);
    }
    let undergrad_c = undergrad_c_resolve(ty);
    if !undergrad_c.is_empty() {
        return undergrad_c;
    }
    let postgrad = postgrad_resolve(ty);
    if !postgrad.is_empty() {
        return postgrad;
    }
    if ty == "shsmu" {
        return shsmu_periods();
    }
    let times: Vec<&str> = match ty {
        "wist" => {
            if !school_name.contains("武汉船舶职业技术学院") {
                return Vec::new();
            }
            WIST_PERIODS.to_vec()
        }
        "qz_fspt" => QZ_FSPT_PERIODS.to_vec(),
        "gdbh" => GDBH_PERIODS.to_vec(),
        "fstvc" => {
            if school_name != "福州软件职业技术学院" {
                return Vec::new();
            }
            let classes: Vec<String> = orgjson::strict_array(source)
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| match row {
                            Value::Object(map) => match map.get("skbjmc") {
                                Some(Value::String(s)) if !grammar::kotlin_trim(s).is_empty() => {
                                    Some(s.clone())
                                }
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if classes.is_empty() {
                return Vec::new();
            }
            let batches: Vec<bool> = {
                let mut out: Vec<bool> = Vec::new();
                for name in &classes {
                    let first = FIRST_BATCH_MAJORS.iter().any(|m| name.contains(m));
                    if !out.contains(&first) {
                        out.push(first);
                    }
                }
                out
            };
            if batches.len() != 1 {
                return Vec::new();
            }
            let morning: &[&str] = if batches[0] {
                &["08:25-09:10", "09:15-10:00", "10:10-10:55", "11:00-11:45"]
            } else {
                &["08:45-09:30", "09:35-10:20", "10:30-11:15", "11:20-12:05"]
            };
            morning.iter().chain(FSTVC_COMMON.iter()).copied().collect()
        }
        _ => return Vec::new(),
    };
    clock_rows(&times)
}

fn clock_rows(times: &[&str]) -> Vec<Row> {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| {
            // Kotlin substringBefore('-')/substringAfter('-') both return the
            // whole string when '-' is missing. This port returns "" for the
            // after side instead; unreachable for the static tables below
            // (every row contains '-'), so the divergence is inert.
            let (before, after) = match time.split_once('-') {
                Some((a, b)) => (a, b),
                None => (*time, ""),
            };
            (index as i32 + 1, before.to_string(), after.to_string())
        })
        .collect()
}

fn space_rows(text: &str) -> Vec<Row> {
    clock_rows(&text.split(' ').collect::<Vec<_>>())
}

// ---- JwUndergradCSourcePeriods ----

fn undergrad_c_resolve(ty: &str) -> Vec<Row> {
    match ty {
        "lngd" => space_rows("08:20-09:05 09:15-10:00 10:10-10:55 11:05-11:50 13:20-14:05 14:15-15:00 15:10-15:55 16:05-16:50 17:15-18:00 18:10-18:55 19:05-19:50 20:00-20:45"),
        "yzzy" => space_rows("08:00-08:40 08:50-09:30 09:40-10:20 10:30-11:10 11:20-12:00 12:50-13:30 13:40-14:20 14:30-15:10 15:20-16:00 16:10-16:50 17:00-17:40 19:30-20:10 20:20-21:00"),
        "thu" => space_rows("08:00-08:45 08:50-09:35 09:50-10:35 10:40-11:25 11:30-12:15 13:30-14:15 14:20-15:05 15:20-16:05 16:10-16:55 17:05-17:50 17:55-18:40 19:20-20:05 20:10-20:55 21:00-21:45"),
        _ => Vec::new(),
    }
}

// ---- JwPostgradSourcePeriods ----

fn postgrad_resolve(ty: &str) -> Vec<Row> {
    match ty {
        "shtu_post" | "shtu_post_2024" => space_rows("08:15-09:00 09:10-09:55 10:15-11:00 11:10-11:55 13:00-13:45 13:55-14:40 15:00-15:45 15:55-16:40 16:50-17:35 18:00-18:45 18:55-19:40 19:50-20:35 20:45-21:30"),
        "xjtu_post" => space_rows("08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 14:30-15:20 15:30-16:20 16:40-17:30 17:40-18:30 19:40-20:30 20:40-21:30 21:40-22:30"),
        "ustc_post" => space_rows("07:50-08:35 08:40-09:25 09:45-10:30 10:35-11:20 11:25-12:10 14:00-14:45 14:50-15:35 15:55-16:40 16:45-17:30 17:35-18:20 19:30-20:15 20:20-21:05 21:10-21:55"),
        "bfa_post" => space_rows("08:30-09:15 09:15-10:00 10:15-11:00 11:00-11:45 13:30-14:15 14:15-15:00 15:15-16:00 16:00-16:45 18:00-18:45 18:45-19:30 19:45-20:30 20:30-21:15"),
        _ => Vec::new(),
    }
}

// ---- Static clock tables, verbatim ----

const WIST_PERIODS: [&str; 12] = [
    "08:10-08:55",
    "09:05-09:50",
    "10:10-10:55",
    "11:05-11:50",
    "12:30-13:10",
    "13:20-14:00",
    "14:00-14:45",
    "14:55-15:40",
    "16:00-16:45",
    "16:55-17:40",
    "19:00-19:45",
    "19:55-20:40",
];

const QZ_FSPT_PERIODS: [&str; 12] = [
    "08:40-09:20",
    "09:25-10:05",
    "10:25-11:05",
    "11:10-11:50",
    "14:00-14:40",
    "14:45-15:25",
    "15:45-16:25",
    "16:30-17:10",
    "19:00-19:40",
    "19:45-20:25",
    "20:35-21:15",
    "21:20-22:00",
];

const GDBH_PERIODS: [&str; 10] = [
    "08:25-09:10",
    "09:20-10:05",
    "10:25-11:10",
    "11:20-12:05",
    "15:00-15:45",
    "15:55-16:40",
    "17:00-17:45",
    "17:55-18:40",
    "19:40-20:25",
    "20:35-21:20",
];

const FSTVC_COMMON: [&str; 8] = [
    "13:50-14:35",
    "14:40-15:25",
    "15:35-16:20",
    "16:25-17:10",
    "18:30-19:15",
    "19:25-20:10",
    "20:20-21:05",
    "21:15-22:00",
];

const FIRST_BATCH_MAJORS: [&str; 18] = [
    "软件技术",
    "移动互联应用技术",
    "信息安全技术应用",
    "智能产品开发与应用",
    "人工智能技术应用",
    "建设工程管理",
    "建筑室内设计",
    "工程造价",
    "建筑智能化工程技术",
    "智能建造技术",
    "现代通信技术",
    "现代移动通信技术",
    "智能互联网络技术",
    "网络规划与优化技术",
    "大数据技术",
    "区块链技术应用",
    "云计算技术应用",
    "工业软件开发技术",
];

const SUES_PERIODS: [&str; 15] = [
    "08:15-08:55",
    "08:55-09:35",
    "09:55-10:40",
    "10:40-11:35",
    "11:35-12:20",
    "13:20-14:00",
    "14:00-14:40",
    "15:00-15:40",
    "15:40-16:20",
    "16:35-17:15",
    "17:15-17:55",
    "18:10-18:50",
    "18:50-19:30",
    "19:35-20:15",
    "20:20-21:00",
];

const SHU_PERIODS: [&str; 12] = [
    "08:00-08:45",
    "08:55-09:40",
    "10:00-10:45",
    "10:55-11:40",
    "13:00-13:45",
    "13:55-14:40",
    "15:00-15:45",
    "15:55-16:40",
    "18:00-18:45",
    "18:55-19:40",
    "20:00-20:45",
    "20:55-21:40",
];

const SHSMU_PERIODS: [(&str, &str); 13] = [
    ("08:00", "08:40"),
    ("08:50", "09:30"),
    ("09:40", "10:20"),
    ("10:30", "11:10"),
    ("11:20", "12:00"),
    ("13:30", "14:10"),
    ("14:20", "15:00"),
    ("15:10", "15:50"),
    ("16:00", "16:40"),
    ("16:50", "17:30"),
    ("17:40", "18:20"),
    ("18:30", "19:10"),
    ("19:20", "20:00"),
];

pub fn shsmu_periods() -> Vec<Row> {
    SHSMU_PERIODS
        .iter()
        .enumerate()
        .map(|(index, (start, end))| (index as i32 + 1, start.to_string(), end.to_string()))
        .collect()
}

// ---- JwAhuSourcePeriods ----

pub fn ahu_resolve(source: &str) -> Vec<Row> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    let units = match root.get("timeTableLayout") {
        Some(Value::Object(layout)) => match layout.get("courseUnitList") {
            Some(Value::Array(items)) => items,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let length = units.len() as i32;
    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&length) {
        return Vec::new();
    }
    let mut indices: Vec<i32> = Vec::new();
    let mut periods: Vec<Row> = Vec::new();
    for row in units {
        // A bad source row invalidates its matrix; never skip it and shift later periods.
        let Value::Object(row) = row else {
            return Vec::new();
        };
        let Some(index) = ahu_integer(row, "indexNo") else {
            return Vec::new();
        };
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&index) || indices.contains(&index) {
            return Vec::new();
        }
        indices.push(index);
        let Some(start) = ahu_integer(row, "startTime").and_then(ahu_clock) else {
            return Vec::new();
        };
        let Some(end) = ahu_integer(row, "endTime").and_then(ahu_clock) else {
            return Vec::new();
        };
        if !Course::is_valid_time_range(&start, &end) {
            return Vec::new();
        }
        periods.push((index, start, end));
    }
    periods.sort_by_key(|r| r.0);
    periods
}

fn ahu_integer(row: &serde_json::Map<String, Value>, key: &str) -> Option<i32> {
    let value = row.get(key)?;
    let raw = orgjson::value_to_string(value);
    let text = grammar::kotlin_trim(&raw);
    static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| fancy_regex::Regex::new(r"\A(?:[0-9]+)\z").expect("digits regex"));
    if !re.is_match(text).unwrap_or(false) {
        return None;
    }
    grammar::java_parse_int(text)
}

fn ahu_clock(value: i32) -> Option<String> {
    if !(0..=2359).contains(&value) || !(0..=59).contains(&(value % 100)) {
        return None;
    }
    Some(format!("{:02}:{:02}", value / 100, value % 100))
}

// ---- JwEcuplSourcePeriods ----

pub fn ecupl_annual_periods(source: &str) -> Vec<Row> {
    let doc = Html::parse_document(source);
    let Some(table) = html::select_first(&doc, "table.listTable") else {
        return Vec::new();
    };
    let Some(row) = html::element_select_first(table, "tr") else {
        return Vec::new();
    };
    let cells = html::element_select(row, "td");
    let cells = &cells[1.min(cells.len())..];
    if cells.is_empty() {
        return Vec::new();
    }
    let time_pair = ecupl_regex(r"([0-9]{1,2}):([0-9]{2})\s*-\s*([0-9]{1,2}):([0-9]{2})");
    let mut out = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        let raw = html::text(*cell);
        let text = grammar::kotlin_trim(&raw);
        let Some(caps) = time_pair.captures(text).ok().flatten().filter(|c| {
            c.get(0)
                .is_some_and(|m| m.start() == 0 && m.end() == text.len())
        }) else {
            return Vec::new();
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let start_hour: i32 = g(1).parse().expect("digits");
        let start_minute: i32 = g(2).parse().expect("digits");
        let end_hour: i32 = g(3).parse().expect("digits");
        let end_minute: i32 = g(4).parse().expect("digits");
        if !(0..=23).contains(&start_hour)
            || !(0..=23).contains(&end_hour)
            || !(0..=59).contains(&start_minute)
            || !(0..=59).contains(&end_minute)
            || start_hour * 60 + start_minute >= end_hour * 60 + end_minute
        {
            return Vec::new();
        }
        out.push((
            index as i32 + 1,
            format!("{start_hour:02}:{start_minute:02}"),
            format!("{end_hour:02}:{end_minute:02}"),
        ));
    }
    out
}

fn ecupl_regex(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(&grammar::java_s(pattern)).expect("ported pattern")
}

// ---- JwNwpuPostSourceMetadata.periods ----

const NWPU_CHANGAN: &str = "08:30-09:15 09:25-10:10 10:30-11:15 11:25-12:10 12:20-13:05 13:05-13:50 14:00-14:45 14:55-15:40 16:00-16:45 16:55-17:40 19:00-19:45 19:55-20:40 20:40-21:25";
const NWPU_YOUYI_WINTER: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 12:10-13:00 13:10-14:00 14:00-14:50 15:00-15:50 16:10-17:00 17:10-18:00 19:00-19:50 20:00-20:50 20:50-21:25";
const NWPU_YOUYI_SUMMER: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 12:10-13:10 13:20-14:20 14:30-15:20 15:30-16:20 16:40-17:30 17:40-18:30 19:30-20:20 20:30-21:20 20:40-21:25";

pub fn nwpu_post_periods(source: &str, month: i32) -> Vec<Row> {
    let doc = Html::parse_document(source);
    let Some(table) = html::select_first(&doc, "#sample-table-1") else {
        return Vec::new();
    };
    let Some(header_row) = html::element_select_first(table, "thead tr") else {
        return Vec::new();
    };
    let headers: Vec<String> = html::element_select(header_row, "th")
        .into_iter()
        .map(html::text)
        .collect();
    let Some(time_column) = headers.iter().position(|h| h.contains("上课时间")) else {
        return Vec::new();
    };
    let times: Vec<String> = html::element_select(table, "tbody tr")
        .into_iter()
        .filter_map(|row| {
            html::element_select(row, "td")
                .get(time_column)
                .map(|c| html::text(*c))
        })
        .collect();
    if times.is_empty() {
        return Vec::new();
    }
    let changan = times.iter().filter(|t| t.contains("长安")).count();
    let youyi = times
        .iter()
        .filter(|t| !t.contains("长安") && t.contains("友谊"))
        .count();
    let ranges = if changan >= youyi {
        NWPU_CHANGAN
    } else if (5..=9).contains(&month) {
        NWPU_YOUYI_SUMMER
    } else {
        NWPU_YOUYI_WINTER
    };
    space_rows(ranges)
}
