//! Calendar fields read from a declared protocol before the user confirms the
//! import. Kotlin parity: JwSourceCalendar.kt + JwThuCapturePayload.kt +
//! JwThuScriptParser.semester()/validSemesterData +
//! JwShsmuCaptureCalendar.date/monday/resolve + util/DateUtils.dateOfWeek
//! (b356e2349).

use std::sync::OnceLock;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use fancy_regex::Regex;
use serde_json::{Map, Value};

use crate::clock::monday_of;
use crate::html;
use crate::orgjson;
use crate::script::grammar;

/// THU/SHSMU reference semester start: JwUndergradClockParser.SHSMU_REFERENCE_DATE.
pub const SHSMU_REFERENCE_DATE: (i32, u32, u32) = (2025, 9, 15);

/// `[0-9]{4}-[0-9]{1,2}-[0-9]{1,2}` matchEntire (Kotlin Regex.matches).
fn parse_date_shape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\A(?:[0-9]{4}-[0-9]{1,2}-[0-9]{1,2})\z").expect("date shape"))
}

/// `[0-9]{4}-[0-9]{2}-[0-9]{2}` matchEntire.
fn strict_date_shape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\A(?:[0-9]{4}-[0-9]{2}-[0-9]{2})\z").expect("strict date shape"))
}

/// JwSourceCalendar.parseDate: shape matchEntire, then uuuu-M-d with
/// ResolverStyle.STRICT, then year >= 1.
pub fn parse_date(value: Option<&str>) -> Option<NaiveDate> {
    let text = grammar::kotlin_trim(value?);
    if !parse_date_shape().is_match(text).unwrap_or(false) {
        return None;
    }
    let mut parts = text.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    (date.year() >= 1).then_some(date)
}

/// DateUtils.dateOfWeek(startDate, week, dayOfWeek) with 1 = Monday.
pub fn date_of_week(start_date: &str, week: i32, day_of_week: i32) -> Option<NaiveDate> {
    let start = NaiveDate::parse_from_str(start_date, "%Y-%m-%d").ok()?;
    Some(
        monday_of(start)
            + Duration::weeks((week - 1) as i64)
            + Duration::days((day_of_week - 1) as i64),
    )
}

/// org.json optString(key) 安卓 API35 生产面: 缺失 -> "";
/// 显式 JSON null -> NULL.toString()="null"(JVM 测试面才回 ""); 其余 toString()。
fn opt_string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(other) => orgjson::value_to_string(other),
    }
}

/// org.json `opt(key) == true`: strict Boolean comparison (string "true" is rejected).
fn boolean_flag(map: &Map<String, Value>, key: &str) -> bool {
    matches!(map.get(key), Some(Value::Bool(true)))
}

/// org.json optBoolean(key, false): Boolean, or the string "true"/"false"
/// (case-insensitive); anything else keeps the default.
fn opt_boolean(map: &Map<String, Value>, key: &str) -> bool {
    match map.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn opt_object<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    match map.get(key) {
        Some(Value::Object(inner)) => Some(inner),
        _ => None,
    }
}

/// org.json opt(key)?.toString()?.toIntOrNull()?.takeIf { it in 1..366 }.
fn bounded_int(map: &Map<String, Value>, key: &str) -> Option<i32> {
    let raw = orgjson::value_to_string(map.get(key)?);
    grammar::java_parse_int(grammar::kotlin_trim(&raw)).filter(|v| (1..=366).contains(v))
}

/// org.json optInt(key, default): Boolean falls back to default, Number uses
/// intValue() (truncation toward zero), String goes through the numeric parser.
/// fix1 F2/F3 控制器授权所有权例外: 升 pub 供 parsers::cf_new 与 parsers::sg_asset
/// 统一消费, 消除两处局部残缺副本。语义未改。
pub fn opt_int(map: &Map<String, Value>, key: &str, default: i32) -> i32 {
    match map.get(key) {
        Some(Value::Number(n)) => n.as_f64().map(|d| d as i32).unwrap_or(default),
        Some(Value::String(s)) => string_to_int(s).unwrap_or(default),
        _ => default,
    }
}

/// org.json JSONObject.stringToInt: Integer.parseInt, else parse the value as
/// a Java double (Double.parseDouble accepts a leading +/-, "1d", "NaN",
/// hex float forms) and apply Number.intValue() truncation.
/// fix1 F2/F3: 随 opt_int 单点升 pub(sg_asset 数组元素 optInt 消费同一语义)。
pub fn string_to_int(text: &str) -> Option<i32> {
    let trimmed = grammar::java_trim(text);
    if let Some(v) = grammar::java_parse_int(trimmed) {
        return Some(v);
    }
    parse_java_double(trimmed).map(|d| d as i32)
}

/// Double.parseDouble subset sufficient for org.json numeric coercion: decimal
/// and exponent forms, optional trailing f/F/d/D suffix, NaN/Infinity, and the
/// hexadecimal floating point forms Java accepts.
fn parse_java_double(text: &str) -> Option<f64> {
    let t = grammar::java_trim(text);
    if t.is_empty() {
        return None;
    }
    let (negative, unsigned) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let value = match unsigned {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        _ => {
            let body = unsigned
                .strip_suffix(['f', 'F', 'd', 'D'])
                .unwrap_or(unsigned);
            if body.is_empty() {
                return None;
            }
            if body.starts_with("0x") || body.starts_with("0X") {
                parse_hex_double(body)?
            } else {
                if !body
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
                {
                    return None;
                }
                body.parse::<f64>().ok()?
            }
        }
    };
    Some(if negative { -value } else { value })
}

/// Java hex float: 0x<hex>[.<hex>]p<decimal exponent> with binary exponent.
fn parse_hex_double(body: &str) -> Option<f64> {
    let digits = &body[2..];
    let (mantissa_text, exponent_text) = digits.split_once(['p', 'P'])?;
    if exponent_text.is_empty() || mantissa_text.is_empty() {
        return None;
    }
    let exponent: i32 = exponent_text.parse().ok()?;
    let mut mantissa = 0f64;
    let mut seen_digit = false;
    let mut fraction = false;
    let mut factor = 1f64 / 16f64;
    for c in mantissa_text.chars() {
        if c == '.' {
            if fraction {
                return None;
            }
            fraction = true;
            continue;
        }
        let digit = c.to_digit(16)? as f64;
        seen_digit = true;
        if fraction {
            mantissa += digit * factor;
            factor /= 16f64;
        } else {
            mantissa = mantissa * 16f64 + digit;
        }
    }
    seen_digit.then(|| mantissa * 2f64.powi(exponent))
}

pub fn resolve_week_count(source: &str, ty: Option<&str>, school_name: &str) -> i32 {
    let ty = ty.unwrap_or("");
    if ty == "nwpu_post" {
        return 22;
    }
    if ty == "studip" {
        return orgjson::android_object(source)
            .map(orgjson::AndroidValue::Object)
            .as_ref()
            .and_then(crate::parsers::studip::teaching_period)
            .map(|period| period.weeks)
            .unwrap_or(0);
    }
    if ty == "wist" && school_name.contains("武汉船舶职业技术学院") {
        return 20;
    }
    let Some(root) = orgjson::strict_object(source) else {
        return 0;
    };
    match ty {
        "sg_asset" => {
            if opt_boolean(&root, "sleepySgAsset") {
                opt_object(&root, "config")
                    .and_then(|config| bounded_int(config, "semesterTotalWeeks"))
                    .unwrap_or(0)
            } else {
                0
            }
        }
        "thu" => thu::semester_json(source)
            .and_then(|raw| orgjson::strict_object(&raw))
            .map(|map| opt_int(&map, "weekCount", 16))
            .unwrap_or(0),
        "ccibe" => opt_object(&root, "calendar")
            .and_then(|calendar| bounded_int(calendar, "allWeek"))
            .unwrap_or(0),
        "cf_new" => {
            let Some(Value::Array(weeks)) = root.get("requestedWeeks") else {
                return 0;
            };
            if !opt_boolean(&root, "sleepyCfNtss") || weeks.is_empty() {
                return 0;
            }
            let mut values = Vec::with_capacity(weeks.len());
            for week in weeks {
                let raw = orgjson::value_to_string(week);
                let Some(value) = grammar::java_parse_int(grammar::kotlin_trim(&raw))
                    .filter(|v| (1..=366).contains(v))
                else {
                    return 0;
                };
                values.push(value);
            }
            values.into_iter().max().unwrap_or(0)
        }
        _ => 0,
    }
}

pub fn resolve_start_date(source: &str, ty: Option<&str>, captured_date: &str) -> String {
    let ty = ty.unwrap_or("");
    if ty == "studip" {
        return orgjson::android_object(source)
            .map(orgjson::AndroidValue::Object)
            .as_ref()
            .and_then(crate::parsers::studip::teaching_period)
            .map(|period| period.monday.to_string())
            .unwrap_or_default();
    }
    if ty == "sg_asset" {
        let config = orgjson::strict_object(source)
            .filter(|root| opt_boolean(root, "sleepySgAsset"))
            .and_then(|root| opt_object(&root, "config").cloned());
        if let Some(config) = config {
            if config.contains_key("semesterStartDate") {
                // The sg_asset branch owns the result once the key exists;
                // capturedDate is not borrowed for this protocol.
                return match config.get("semesterStartDate") {
                    Some(Value::String(raw)) => parse_date(Some(raw))
                        .map(|date| monday_of(date).to_string())
                        .unwrap_or_default(),
                    _ => String::new(),
                };
            }
        }
    }
    if ty == "shsmu" {
        let Some(root) = orgjson::strict_object(source) else {
            return String::new();
        };
        return shsmu::resolve(&root)
            .map(|date| date.to_string())
            .unwrap_or_default();
    }
    let declared = match ty {
        "ccibe" => orgjson::strict_object(source).and_then(|root| {
            opt_object(&root, "calendar").map(|calendar| opt_string(calendar, "startTime"))
        }),
        "cppu" => orgjson::strict_object(source).map(|root| opt_string(&root, "startDate")),
        "banner" => crate::parsers::banner::term_start_date(source).map(|date| date.to_string()),
        _ => None,
    };
    let Some(date) = parse_date(declared.as_deref()).or_else(|| parse_date(Some(captured_date)))
    else {
        return String::new();
    };
    monday_of(date).to_string()
}

// ---------------------------------------------------------------------------
// THU capture envelope — JwThuCapturePayload.kt
// ---------------------------------------------------------------------------

pub mod thu {
    use super::*;

    /// Jsoup.select("[name=p_xnxq]").map { it.val().trim() }
    /// .filter(String::isNotEmpty).distinct().singleOrNull() + shape matchEntire.
    pub fn semester(html_source: &str) -> Option<String> {
        static SHAPE: OnceLock<Regex> = OnceLock::new();
        let doc = scraper::Html::parse_document(html_source);
        let mut values: Vec<String> = Vec::new();
        for el in html::select(&doc, "[name=p_xnxq]") {
            let raw = el.value().attr("value").unwrap_or("");
            let value = grammar::kotlin_trim(raw);
            if !value.is_empty() && !values.iter().any(|v| v == value) {
                values.push(value.to_string());
            }
        }
        if values.len() != 1 {
            return None;
        }
        let value = values.pop()?;
        let re = SHAPE
            .get_or_init(|| Regex::new(r"\A(?:[0-9]+(?:-[0-9]+)*)\z").expect("semester shape"));
        re.is_match(&value).unwrap_or(false).then_some(value)
    }

    pub fn same_semester(before: &str, after: &str) -> bool {
        matches!((semester(before), semester(after)), (Some(a), Some(b)) if a == b)
    }

    pub fn calendar_url(html_source: &str) -> Option<String> {
        semester(html_source).map(|s| format!("https://schedule-data.netlify.app/{s}.json"))
    }

    /// JwThuCapturePayload.wrap: both preconditions throw in Kotlin; the Rust
    /// port returns Err with the same message so callers keep the failure.
    pub fn wrap(html_source: &str, semester_json: &str) -> Result<String, String> {
        let selected =
            semester(html_source).ok_or_else(|| "未找到唯一的清华学期字段".to_string())?;
        if !valid_calendar(semester_json) {
            return Err("清华学期日历数据无效".to_string());
        }
        let data = orgjson::strict_object(semester_json)
            .ok_or_else(|| "清华学期日历数据无效".to_string())?;
        let envelope = serde_json::json!({
            "sleepyThuCapture": true,
            "semester": selected,
            "html": html_source,
            "semesterData": data,
        });
        Ok(envelope.to_string())
    }

    pub fn html_or_original(source: &str) -> String {
        let Some(root) = orgjson::strict_object(source) else {
            return source.to_string();
        };
        if !root.contains_key("sleepyThuCapture") {
            return source.to_string();
        }
        read(&root).map(|(html, _)| html).unwrap_or_default()
    }

    pub fn semester_json(source: &str) -> Option<String> {
        let root = orgjson::strict_object(source)?;
        read(&root).map(|(_, calendar)| calendar)
    }

    fn read(root: &Map<String, Value>) -> Option<(String, String)> {
        if !boolean_flag(root, "sleepyThuCapture") {
            return None;
        }
        let html_source = match root.get("html") {
            Some(Value::String(s)) => s.clone(),
            _ => return None,
        };
        let selected = semester(&html_source)?;
        if root.get("semester") != Some(&Value::String(selected)) {
            return None;
        }
        let calendar = match root.get("semesterData") {
            Some(Value::Object(map)) => Value::Object(map.clone()).to_string(),
            _ => return None,
        };
        valid_calendar(&calendar).then_some((html_source, calendar))
    }

    pub fn valid_calendar(raw: &str) -> bool {
        let Some(root) = orgjson::strict_object(raw) else {
            return false;
        };
        (root.contains_key("weekCount") || root.contains_key("reschedule"))
            && valid_semester_data(&root)
    }

    /// JwThuScriptParser.semester(): integer() requires a Number whose double
    /// equals its int32 truncation, weekCount defaults to 16 when null,
    /// reschedule rows carry 2 or 4 integers, and conflicting moves for the
    /// same (week, day) fail while identical duplicates pass.
    fn valid_semester_data(root: &Map<String, Value>) -> bool {
        semester_data(root).is_some()
    }

    /// semester_data 的一条调课: ((week, day), (targetWeek, targetDay))。
    type SemesterMove = ((i32, i32), (i32, i32));

    /// JwThuScriptParser.semester()(:208-234) 的结构化对位: 校验语义与
    /// valid_semester_data 单点共享, 返回 (weekCount, moves);
    /// moves 元素 ((week, day), (targetWeek, targetDay)), distinct 保序,
    /// 同坐标异目标整体失败, 同坐标同目标重复通过。
    /// jw-5 长尾 THU 批消费(parsers::thu_script)。
    pub(crate) fn semester_data(root: &Map<String, Value>) -> Option<(i32, Vec<SemesterMove>)> {
        fn integer(value: &Value) -> Option<i32> {
            let number = match value {
                Value::Number(n) => n.as_f64()?,
                _ => return None,
            };
            let narrowed = number as i32;
            (narrowed as f64 == number).then_some(narrowed)
        }
        let count = match root.get("weekCount") {
            None | Some(Value::Null) => 16,
            Some(value) => integer(value)?,
        };
        if !(1..=366).contains(&count) {
            return None;
        }
        let rows = match root.get("reschedule") {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) => Some(items.as_slice()),
            Some(_) => return None,
        };
        let empty: [Value; 0] = [];
        let mut moves: Vec<((i32, i32), (i32, i32))> = Vec::new();
        for row in rows.unwrap_or(&empty) {
            let Value::Array(cells) = row else {
                return None;
            };
            if cells.len() != 2 && cells.len() != 4 {
                return None;
            }
            let week = integer(&cells[0])?;
            let day = integer(&cells[1])?;
            if !(1..=366).contains(&week) || !(1..=7).contains(&day) {
                return None;
            }
            let target = if cells.len() == 2 {
                (0, 0)
            } else {
                (integer(&cells[2])?, integer(&cells[3])?)
            };
            let valid_target =
                target == (0, 0) || ((1..=366).contains(&target.0) && (1..=7).contains(&target.1));
            if !valid_target {
                return None;
            }
            moves.push(((week, day), target));
        }
        for (key, target) in &moves {
            if moves.iter().any(|(k, t)| k == key && t != target) {
                return None;
            }
        }
        let mut distinct: Vec<((i32, i32), (i32, i32))> = Vec::new();
        for mv in moves {
            if !distinct.contains(&mv) {
                distinct.push(mv);
            }
        }
        Some((count, distinct))
    }
}

// ---------------------------------------------------------------------------
// SHSMU capture calendar — JwShsmuCaptureCalendar.kt
// ---------------------------------------------------------------------------

pub mod shsmu {
    use super::*;

    /// `[0-9]{4}-[0-9]{2}-[0-9]{2}` matchEntire, uuuu-MM-dd STRICT, year >= 1.
    pub fn date(text: &str) -> Option<NaiveDate> {
        if !strict_date_shape().is_match(text).unwrap_or(false) {
            return None;
        }
        let date = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
        (date.year() >= 1).then_some(date)
    }

    /// JwShsmuCaptureCalendar.monday: minusDays(dayOfWeek.value - 1).
    pub fn monday(text: &str) -> Option<NaiveDate> {
        date(text).map(monday_of)
    }

    pub fn is_dated_capture(source: &str) -> bool {
        orgjson::strict_object(source)
            .map(|root| boolean_flag(&root, "sleepyShsmuCapture"))
            .unwrap_or(false)
    }

    pub fn resolve(root: &Map<String, Value>) -> Option<NaiveDate> {
        if !root.contains_key("sleepyShsmuCapture") {
            return NaiveDate::from_ymd_opt(
                SHSMU_REFERENCE_DATE.0,
                SHSMU_REFERENCE_DATE.1,
                SHSMU_REFERENCE_DATE.2,
            );
        }
        if !boolean_flag(root, "sleepyShsmuCapture") {
            return None;
        }
        let range_start = date(&opt_string(root, "rangeStart"))?;
        let range_end = date(&opt_string(root, "rangeEnd"))?;
        if range_end < range_start {
            return None;
        }
        match opt_string(root, "semesterStartBasis").as_str() {
            "USER_CONFIRMED" | "EXISTING_TABLE" => {}
            _ => return None,
        }
        let start = date(&opt_string(root, "semesterStartDate"))?;
        (start.weekday() == Weekday::Mon).then_some(start)
    }

    /// JwShsmuCaptureCalendar.Basis(:11)。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Basis {
        UserConfirmed,
        ExistingTable,
    }

    impl Basis {
        fn name(self) -> &'static str {
            match self {
                Basis::UserConfirmed => "USER_CONFIRMED",
                Basis::ExistingTable => "EXISTING_TABLE",
            }
        }
    }

    /// bind(:38-58): require/error 全部以 Err(同文案)上抛。
    pub fn bind(source: &str, first_week_date: &str, basis: Basis) -> Result<String, String> {
        let mut root = orgjson::strict_object(source)
            .ok_or_else(|| "不是上海交通大学医学院日期课表".to_string())?;
        if !boolean_flag(&root, "sleepyShsmuCapture") {
            return Err("不是上海交通大学医学院日期课表".to_string());
        }
        let start = monday(first_week_date).ok_or_else(|| "请确认第一周的日期".to_string())?;
        let range_start =
            date(&opt_string(&root, "rangeStart")).ok_or_else(|| "缺少采集起始日期".to_string())?;
        let range_end =
            date(&opt_string(&root, "rangeEnd")).ok_or_else(|| "缺少采集结束日期".to_string())?;
        if range_end < range_start {
            return Err("采集日期范围无效".to_string());
        }
        let list = root
            .get("list")
            .and_then(Value::as_array)
            .ok_or_else(|| "缺少日期课程".to_string())?;
        for item in list {
            let Some(item) = item.as_object() else {
                continue;
            };
            if grammar::kotlin_trim(&opt_string(item, "Curriculum")).is_empty() {
                continue;
            }
            // take(10) = UTF-16 前 10 码元。
            let head: String = opt_string(item, "Start")
                .encode_utf16()
                .take(10)
                .collect::<Vec<u16>>()
                .iter()
                .map(|&u| char::from_u32(u as u32).unwrap_or('\u{FFFD}'))
                .collect();
            let Some(lesson_date) = date(&head) else {
                continue;
            };
            let week = (lesson_date - start).num_days() / 7 + 1;
            if lesson_date < start || week > 366 {
                return Err("第一周日期必须覆盖全部已采集课程，请核对开学日期".to_string());
            }
        }
        root.insert("semesterStartDate".into(), Value::String(start.to_string()));
        root.insert(
            "semesterStartBasis".into(),
            Value::String(basis.name().to_string()),
        );
        Ok(Value::Object(root).to_string())
    }

    /// rebase(:61-74): 每行一门绝对日期课; ChronoUnit.WEEKS.between(next, old)
    /// 向零截断。require/error 以 Err(同文案)上抛。
    pub fn rebase(
        courses: &[crate::course::Course],
        old_origin: &str,
        first_week_date: &str,
    ) -> Result<Vec<crate::course::Course>, String> {
        let old = date(old_origin)
            .filter(|d| d.weekday() == Weekday::Mon)
            .ok_or_else(|| "日期课程缺少原始学期起点".to_string())?;
        let next = monday(first_week_date).ok_or_else(|| "请确认第一周的日期".to_string())?;
        let shift = ((old - next).num_days() / 7) as i32;
        let mut out = Vec::new();
        for course in courses {
            if course.course_type != 0
                || course.start_week != course.end_week
                || !(1..=7).contains(&course.day)
            {
                return Err("日期课程格式无效，请重新采集".to_string());
            }
            let week = course.start_week + shift;
            if !(1..=366).contains(&week) {
                return Err("第一周日期必须覆盖全部已采集课程，请核对开学日期".to_string());
            }
            let mut rebased = course.clone();
            rebased.start_week = week;
            rebased.end_week = week;
            out.push(rebased);
        }
        Ok(out)
    }
}
