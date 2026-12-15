//! ECUPL parser chain, ported as the minimal dependency set of the
//! source-period annualSelected gate (JwSourcePeriods.kt:24-32).
//! Kotlin parity (b356e2349): JwEcuplScriptParser.kt (script branch),
//! JwEcuplParser.kt (annual branch), JwClassicEamsParser.kt (shared decoder),
//! JwEcuplDetails.kt, JwEcuplSuperParser.kt (fallback order).
//!
//! The annual branch needs the classic decoder; the decoder needs the script
//! branch for its time-activity fallback. Both live here to keep that cycle
//! inside one module.

pub mod annual;
pub mod classic;
pub mod script;

pub use annual::super_generate;
pub use annual::{
    generate as annual_generate, has_annual_schedule_data as annual_has_data,
    re_list_table_contains, RE_LIST_TABLE,
};
pub use classic::{
    generate as classic_generate, generate_with_transform as classic_generate_with_transform,
};
pub use script::{
    generate as script_generate, hhmm, parse_week_bitmap as script_parse_week_bitmap,
    source_periods as script_source_periods, RE_COURSE_TABLE, RE_NEW_ACTIVITY, RE_NEW_ACTIVITY_8,
    RE_TIME_PAIR,
};

use indexmap::IndexMap;
use scraper::Html;

use crate::html;
use crate::script::grammar;

/// JwEcuplDetails.kt — detail rows keyed by 课程序号, last table wins (buildMap.put).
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
            // Kotlin toFloatOrNull accepts trailing f/F/d/D and NaN/Infinity;
            // the isFinite gate then keeps only finite values.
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

/// Kotlin String.toFloatOrNull() = Java Float.parseFloat acceptance:
/// optional sign, decimal/exponent forms, trailing f/F/d/D, HexFloatingPoint
/// and NaN/Infinity literals. The only consumers here gate on isFinite and
/// simple decimal text, so hex forms parse via the decimal fallback of None.
pub(crate) fn java_parse_float(s: &str) -> Option<f32> {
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
        return None; // hex float literals never appear in these tables
    }
    // Java grammar: digits with optional '.' and exponent, or '.' with digits.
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
    body.parse::<f32>().ok().map(|v| v * sign)
}

/// Java String regex helpers shared by both branches.
pub(crate) fn regex(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(&grammar::java_s(pattern)).expect("ported pattern compiles")
}

pub(crate) fn matches_entire(re: &fancy_regex::Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// Kotlin Regex.escape — quote every non-alphanumeric ASCII char.
pub(crate) fn regex_escape(literal: &str) -> String {
    let mut out = String::new();
    for c in literal.chars() {
        if !c.is_ascii_alphanumeric() && c != '_' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
