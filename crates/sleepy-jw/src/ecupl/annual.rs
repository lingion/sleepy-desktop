//! ECUPL annual branch + Super fallback — Kotlin parity: JwEcuplParser.kt and
//! JwEcuplSuperParser.kt (b356e2349). Coordinates come from TaskActivity/index
//! via the classic decoder with an academic-week-origin bitmap transform;
//! the detail table supplies names, teachers, credits and notes.

use std::sync::OnceLock;

use chrono::{Datelike, NaiveDate, Weekday};
use fancy_regex::Regex;

use crate::course::Course;
use crate::ecupl::{classic, details, regex, script as ecupl_script};
use crate::script::source::ScriptSource;

pub const RE_LIST_TABLE: &str = r#"<table[^>]*class="listTable"[^>]*>"#;

const TASK_MARKER: &str = r"new\s+TaskActivity\s*\(";
const YEAR_MARKER: &str = r"new\s+CourseTable\s*\(\s*(\d{4})\s*,\s*\d+\s*\)";

fn list_table_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| regex(RE_LIST_TABLE))
}

pub fn re_list_table_contains(source: &str) -> bool {
    list_table_regex().is_match(source).unwrap_or(false)
}

pub fn has_annual_schedule_data(source: &str) -> bool {
    let script = ScriptSource::new(source);
    !script.matches(TASK_MARKER).is_empty() && script.marshal_arguments().is_some()
}

pub fn generate(source: &str) -> Vec<Course> {
    let script = ScriptSource::new(source);
    let annual_marshal = script.marshal_arguments();
    let has_annual = !script.matches(TASK_MARKER).is_empty() && annual_marshal.is_some();
    if !has_annual || !re_list_table_contains(source) {
        return ecupl_script::generate(source);
    }
    let Some(marshal) = annual_marshal else {
        return Vec::new();
    };
    let Some(origin) = marshal.first().copied().filter(|v| (2..=54).contains(v)) else {
        return Vec::new();
    };
    let Some(week_count) = marshal.get(2).copied().filter(|v| (1..=64).contains(v)) else {
        return Vec::new();
    };
    let Some(year) = script
        .matches(YEAR_MARKER)
        .first()
        .and_then(|m| m.group(1).parse::<i32>().ok())
    else {
        return Vec::new();
    };
    // 6.6.2 ECUPLParser.OooOOo0 year-wrap branch: extra week when Dec 31 is Saturday.
    let year_offset =
        if NaiveDate::from_ymd_opt(year, 12, 31).map(|d| d.weekday()) == Some(Weekday::Sat) {
            55
        } else {
            54
        };
    let transform = |bitmap: &str| -> String {
        if bitmap.chars().any(|c| c != '0' && c != '1') || bitmap.len() < (origin - 1) as usize {
            return String::new();
        }
        let prefix: String = bitmap.chars().take((origin - 1) as usize).collect();
        if !prefix.contains('1') {
            bitmap
                .chars()
                .skip((origin - 2) as usize)
                .take((week_count + 1) as usize)
                .collect()
        } else {
            let shifted = format!("{}{}", "0".repeat((year_offset - origin) as usize), bitmap);
            shifted.chars().take((week_count + 1) as usize).collect()
        }
    };
    let courses = classic::generate_with_transform(source, &transform);
    let detail_map = details(source);
    courses
        .into_iter()
        .map(|course| {
            let code = course
                .name
                .rsplit_once('(')
                .map(|(_, tail)| tail.strip_suffix(')').unwrap_or(tail).to_string())
                .unwrap_or_default();
            match detail_map.get(&code) {
                None => course,
                Some(detail) => Course {
                    name: detail.name.clone(),
                    teacher: detail.teacher.clone(),
                    credit: detail.credit,
                    note: detail.note.clone(),
                    ..course
                },
            }
        })
        .collect()
}

pub fn confidence(source: &str) -> i32 {
    if re_list_table_contains(source) && has_annual_schedule_data(source) {
        let script = ScriptSource::new(source);
        if !script
            .matches(r"new\s+CourseTable\s*\(\s*\d{4}\s*,\s*\d+\s*\)")
            .is_empty()
        {
            return 100;
        }
    }
    let mut hits = 0;
    if re_list_table_contains(source) {
        hits += 3;
    }
    if regex(r"<td[^>]*>([^<]*(?:法|律|学|课)[^<]*)</td>")
        .is_match(source)
        .unwrap_or(false)
    {
        hits += 2;
    }
    if regex(r"<td[^>]*>([^<]*(?:教授|老师|讲师|[一-龥]{2,4})[^<]*)</td>")
        .is_match(source)
        .unwrap_or(false)
    {
        hits += 1;
    }
    if regex(r"(\d+)\s*[-~]\s*(\d+)\s*(?:(单|双)|每周)?")
        .is_match(source)
        .unwrap_or(false)
    {
        hits += 2;
    }
    match hits {
        h if h >= 7 => 95,
        h if h >= 5 => 80,
        h if h >= 3 => 60,
        h if h >= 1 => 30,
        _ => 0,
    }
}

/// JwEcuplParser.matchedFeatures(:97-105): 六锚按序, 全空补 guard。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if has_annual_schedule_data(source) {
        out.push("ecupl:annual-week-origin".to_string());
    }
    if re_list_table_contains(source) {
        out.push("ecupl:r1-listTable".to_string());
    }
    if regex(r"<td[^>]*>([^<]*(?:法|律|学|课)[^<]*)</td>")
        .is_match(source)
        .unwrap_or(false)
    {
        out.push("ecupl:r3-courseName".to_string());
    }
    if regex(r"<td[^>]*>([^<]*(?:教授|老师|讲师|[一-龥]{2,4})[^<]*)</td>")
        .is_match(source)
        .unwrap_or(false)
    {
        out.push("ecupl:r4-teacher".to_string());
    }
    if regex(r"(\d+)\s*[-~]\s*(\d+)\s*(?:(单|双)|每周)?")
        .is_match(source)
        .unwrap_or(false)
    {
        out.push("ecupl:r9-weekRange".to_string());
    }
    if regex(r"(\d+)\s*[-~]\s*(\d+)\s*节?")
        .is_match(source)
        .unwrap_or(false)
    {
        out.push("ecupl:r10-section".to_string());
    }
    if out.is_empty() {
        out.push("guard:no-ecupl-markers".to_string());
    }
    out
}

/// JwEcuplSuperParser.generateCourseList: first nonempty annual result wins;
/// the two representations are not additive.
pub fn super_generate(source: &str) -> Vec<Course> {
    let annual = generate(source);
    if !annual.is_empty() {
        return annual;
    }
    ecupl_script::generate(source)
}
