//! 总分派链(ScheduleParser.kt, 基线 b356e2349, 1486 行)对位移植。
//! 分派序(代码真源 :118-137): native v>1 拒绝 → v1 → Excel Frameset →
//! courseDetailJson 分享文本 → WakeUp JSON → ICS → HTML → CSV → 纯文本。
//! native 命中转调 core-3 native_parser(传原始文本, 其内部重做 trim/归一/marker, 语义等价)。
//! 1:1 含缺陷保留: Excel Frameset 只认 frameset 不认 meta(issue#6)、
//! intOrZero 显式非法值落 0 不触发默认、分享文本 raw 路径 note 恒空 color 恒默认。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

use chrono::{Datelike, Local, NaiveDate, NaiveTime, Timelike};
use fancy_regex::Regex;
use indexmap::IndexMap;

use super::kotlinx_json::{parse_to_json_element, KxValue};
use super::native::detect_version;
use super::native_parser::{extract_marked_body, normalize_full_width};
use super::{java_lines, kotlin_is_blank, kotlin_to_int, kotlin_trim, monday_of};
use crate::model::{decode_selected_weeks, encode_selected_weeks, Course};
use crate::time_table::parse_nodes;

pub use super::native::AUTO_COLOR;
pub use super::native_parser::{ParseError, ParseResult, ParsedPeriodTable, TableField};

/// Java/Kotlin Regex \s/\d 是 ASCII 口径 — 展开为显式 ASCII 类。
/// 只适用于 \s/\d 不出现在字符类内部的 pattern; 类内含 \s 的 pattern 手写展开。
fn jregex(src: &str) -> Regex {
    Regex::new(
        &src.replace("\\s", "[ \\t\\n\\x0B\\f\\r]")
            .replace("\\d", "[0-9]"),
    )
    .unwrap()
}

/// LocalDate.now(AppClock): Asia/Shanghai 今天(不归周一, 与 today_monday 区分)。
fn today_app() -> String {
    Local::now()
        .with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap())
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

/// kotlinx JsonPrimitive.content 语义(KxValue 单点真源在 kotlinx_json 模块):
/// Null 的 content 是字面 "null"(不是 None), 容器类型 → None(基线 .jsonPrimitive 会抛,
/// 本方案保留原有"缺省"容忍面, 只修 G3 三态)。
fn prim_content(v: &KxValue) -> Option<String> {
    v.content().map(str::to_string)
}

/// kotlinx contentOrNull: JsonNull → None, 其余同 content。
fn prim_content_or_null(v: Option<&KxValue>) -> Option<String> {
    v?.content_or_null().map(str::to_string)
}

/// 键位版 .content(G3 态1): 键缺 → None; 显式 null → Some("null")。
fn prim_content_at(v: Option<&KxValue>) -> Option<String> {
    v.and_then(prim_content)
}

/// root/tableInfo 定位: 缺键 → None; 其余一律走 .jsonObject 访问闸(G3 态2:
/// 显式 null 不能被折算成缺省)。
fn get_obj(v: Option<&KxValue>) -> Result<Option<&KxValue>, ParseError> {
    match v {
        None => Ok(None),
        Some(el) => {
            el.check_object().map_err(ParseError::Internal)?;
            Ok(Some(el))
        }
    }
}

/// courses/timeList 等数组位: 缺键 → None, 非数组 → 错。
fn get_arr(v: Option<&KxValue>) -> Result<Option<&[KxValue]>, ParseError> {
    match v {
        None => Ok(None),
        Some(el) => Ok(Some(el.as_array().map_err(ParseError::Internal)?)),
    }
}

/// intOrZero(): content.toIntOrNull() ?: 0 — 显式非法值落 0, 不触发外层 elvis 默认。
fn int_or_zero(v: &KxValue) -> i32 {
    v.int_or_zero()
}

/// java.net.URLDecoder.decode(s, "UTF-8"): '+' → 空格, %XX 字节流按 UTF-8 解码。
fn url_decode(s: &str) -> Result<String, ParseError> {
    let mut bytes: Vec<u8> = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                bytes.push(b' ');
                i += 1;
            }
            b'%' => {
                if i + 2 >= b.len() {
                    return Err(ParseError::Internal(
                        "URLDecoder: Incomplete trailing escape (%) pattern".into(),
                    ));
                }
                let hex = std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(v) => {
                        bytes.push(v);
                        i += 3;
                    }
                    None => {
                        return Err(ParseError::Internal(
                            "URLDecoder: Illegal hex characters in escape (%) pattern".into(),
                        ));
                    }
                }
            }
            c => {
                bytes.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(bytes).map_err(|_| ParseError::Internal("URLDecoder: Invalid UTF-8".into()))
}

/// Java Math.round(Double) = floor(x + 0.5)。
fn java_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// LocalDate.parse 严格 ISO(yyyy-MM-dd, 两位月日); 失败 → None。
fn strict_iso_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return None;
    }
    let y = kotlin_to_int(&s[0..4])?;
    let m = kotlin_to_int(&s[5..7])? as u32;
    let d = kotlin_to_int(&s[8..10])? as u32;
    NaiveDate::from_ymd_opt(y, m, d).map(|date| date.format("%Y-%m-%d").to_string())
}

/// 分派入口(ScheduleParser.kt:100-139)。
pub fn parse(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    let raw = kotlin_trim(text);
    if raw.is_empty() {
        return Err(ParseError::Empty);
    }
    let trimmed = extract_marked_body(&normalize_full_width(raw));
    let original = extract_marked_body(raw);
    let original_body = strip_to_brace(&original);
    let body = strip_to_brace(&trimmed);

    let version = detect_version(&trimmed);
    if version > 1 {
        return Err(ParseError::FutureVersion(version));
    }
    if version == 1 {
        // 传原始文本: native_parser 内部重做 trim/归一/marker 剥除, 与安卓传 trimmed+original 等价
        return super::native_parser::parse(raw, default_table_id, default_color);
    }
    if is_excel_frameset(&trimmed) {
        return Err(ParseError::Internal(excel_frameset_error(&trimmed)));
    }
    if body.contains("\"courseDetailJson\"") {
        return parse_wakeup_share_text(&body, default_table_id, &original_body);
    }
    if body.starts_with('{') && (body.contains("\"courses\"") || body.contains("\"tableInfo\"")) {
        return parse_wakeup_json(&body, default_table_id, default_color, &original_body);
    }
    if body.starts_with("BEGIN:VCALENDAR") || body.starts_with("BEGIN:VEVENT") {
        return parse_ics(&body, default_table_id, default_color);
    }
    if starts_with_any_tag(&trimmed) {
        return parse_html(&trimmed, default_table_id, default_color);
    }
    if is_likely_csv(&trimmed) {
        return parse_csv(&trimmed, default_table_id, default_color);
    }
    parse_simple_text(&trimmed, default_table_id, default_color)
}

/// 不以 { 开头但含 { → 从首个 { 截取(剥分享前缀)。
fn strip_to_brace(s: &str) -> String {
    if !s.starts_with('{') {
        if let Some(idx) = s.find('{') {
            return s[idx..].to_string();
        }
    }
    s.to_string()
}

fn starts_with_any_tag(s: &str) -> bool {
    let t = kotlin_trim(s).to_lowercase();
    if t.starts_with("<!doctype") || t.starts_with("<?xml") {
        return true;
    }
    ["html", "body", "table", "div", "section", "article"]
        .iter()
        .any(|tag| t.starts_with(&format!("<{tag}")))
}

/// Excel Frameset 识别(issue#6): 只认 frameset 不认 meta。
pub fn is_excel_frameset(html: &str) -> bool {
    let lower = html.to_lowercase();
    if !lower.contains("<frameset") {
        return false;
    }
    static SHEET: LazyLock<Regex> = LazyLock::new(|| jregex(r"\.files/sheet\d+\.html"));
    lower.contains("excel workbook frameset") || SHEET.is_match(&lower).unwrap_or(false)
}

/// frameset 里 shLink / frame src 指向的 sheet 文件引用; 无 → 空串。
pub fn excel_sheet_ref(html: &str) -> String {
    static SH_LINK: LazyLock<Regex> =
        LazyLock::new(|| jregex(r#"(?i)<link[^>]*id\s*=\s*"?shLink"?[^>]*>"#));
    static FRAME: LazyLock<Regex> =
        LazyLock::new(|| jregex(r#"(?i)<frame[^>]*src\s*=\s*"?([^">]*)"?"?[^>]*>"#));
    // [^">\s] 类内 \s 手写展开
    static HREF: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?i)href\\s*=\\s*\"?([^\"> \\t\\n\\x0B\\f\\r]+)\"?").unwrap());
    static SRC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?i)src\\s*=\\s*\"?([^\"> \\t\\n\\x0B\\f\\r]+)\"?").unwrap());
    let m = SH_LINK
        .find(html)
        .ok()
        .flatten()
        .or_else(|| FRAME.find(html).ok().flatten());
    let Some(m) = m else { return String::new() };
    let value = m.as_str();
    let cap = HREF
        .captures(value)
        .ok()
        .flatten()
        .or_else(|| SRC.captures(value).ok().flatten());
    cap.and_then(|c| c.get(1))
        .map(|g| kotlin_trim(g.as_str()).to_string())
        .unwrap_or_default()
}

fn excel_frameset_error(html: &str) -> String {
    let r = excel_sheet_ref(html);
    let extra = if !kotlin_is_blank(&r) {
        format!("（课表在附属文件 {r} 里，本应用无法读取）")
    } else {
        String::new()
    };
    format!("这是 Excel 导出的网页{extra}，无法直接解析。请在 Excel 中另存为 CSV 文件或普通网页（不要选「单个文件网页/网页-筛选」格式）后重新导入")
}

/// CSV 判别(:224-232): 至少 1 换行 + 首行含逗号 + 课程类键 + (教师类或星期/周次类键)。
fn is_likely_csv(s: &str) -> bool {
    if s.chars().filter(|c| *c == '\n').count() < 1 {
        return false;
    }
    let lines = java_lines(s);
    let Some(first) = lines.first() else {
        return false;
    };
    let first = first.to_lowercase();
    if !first.contains(',') {
        return false;
    }
    let has_course = first.contains("课程") || first.contains("course") || first.contains("name");
    let has_teacher = first.contains("教师") || first.contains("老师") || first.contains("teacher");
    let has_day = first.contains("星期")
        || first.contains("周几")
        || first.contains("day")
        || first.contains("周次");
    has_course && (has_teacher || has_day)
}

/// 无损收尾(:290-310): nodesPerDay = max(作息声明, 课程到达); timeJson 不伪造。
fn lossless(
    table_name: &str,
    start_date: &str,
    courses: Vec<Course>,
    time_json: &str,
    declared_nodes: i32,
    period_table: Option<ParsedPeriodTable>,
) -> ParseResult {
    let reach = courses
        .iter()
        .map(|c| c.start_node + c.step - 1)
        .max()
        .unwrap_or(0);
    ParseResult {
        table_name: table_name.to_string(),
        start_date: start_date.to_string(),
        courses,
        time_json: time_json.to_string(),
        nodes_per_day: declared_nodes.max(reach),
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 0,
        group_ids_authoritative: false,
        period_table,
        import_source_json: String::new(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: BTreeSet::new(),
    }
}

/// 输入没写的表名、开始日期(空白即未声明), 对位安卓 ScheduleParser.undeclaredFields。
fn undeclared_fields(name: Option<&str>, start_date: Option<&str>) -> BTreeSet<TableField> {
    let declared = |value: Option<&str>| value.is_some_and(|v| !kotlin_is_blank(v));
    let mut out = BTreeSet::new();
    if !declared(name) {
        out.insert(TableField::Name);
    }
    if !declared(start_date) {
        out.insert(TableField::StartDate);
    }
    out
}

struct HarvestedTime {
    time_json: String,
    nodes_per_day: i32,
    period_table: Option<ParsedPeriodTable>,
}

/// tableInfo 收割(:326-359): Sleepy time 原文优先, WakeUp timeList 逐条转。
fn harvest_time_from_table_info(
    root: &KxValue,
    table_name: &str,
) -> Result<HarvestedTime, ParseError> {
    let Some(table_info) = get_obj(root.get("tableInfo"))? else {
        return Ok(HarvestedTime {
            time_json: String::new(),
            nodes_per_day: 0,
            period_table: None,
        });
    };
    let declared = table_info
        .get("nodesPerDay")
        .map(KxValue::int_or_zero)
        .unwrap_or(0);
    if let Some(time) = prim_content_or_null(table_info.get("time")) {
        if !kotlin_is_blank(&time) {
            let nodes = parse_nodes(&time);
            if !nodes.is_empty() {
                let nodes_per_day = nodes.last().unwrap().node.max(declared);
                return Ok(HarvestedTime {
                    time_json: time.clone(),
                    nodes_per_day,
                    period_table: Some(ParsedPeriodTable {
                        source_id: 0,
                        name: table_name.to_string(),
                        nodes_per_day,
                        time_json: time,
                    }),
                });
            }
        }
    }
    let Some(time_list) = get_arr(table_info.get("timeList"))? else {
        return Ok(HarvestedTime {
            time_json: String::new(),
            nodes_per_day: declared,
            period_table: None,
        });
    };
    let mut node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();
    for el in time_list {
        let obj = get_obj(Some(el))?
            .ok_or_else(|| ParseError::Internal("Element is not a JsonObject".into()))?;
        let Some(node) = obj.get("node").map(int_or_zero) else {
            continue;
        };
        let Some(st) =
            prim_content_or_null(obj.get("startTime")).and_then(|s| parse_hm_lenient(&s))
        else {
            continue;
        };
        let Some(et) = prim_content_or_null(obj.get("endTime")).and_then(|s| parse_hm_lenient(&s))
        else {
            continue;
        };
        if node >= 1 && st < et {
            node_times.insert(node, (st, et));
        }
    }
    if node_times.is_empty() {
        return Ok(HarvestedTime {
            time_json: String::new(),
            nodes_per_day: declared,
            period_table: None,
        });
    }
    let built = build_time_json(&node_times);
    let nodes_per_day = (*node_times.keys().next_back().unwrap()).max(declared);
    Ok(HarvestedTime {
        time_json: built.clone(),
        nodes_per_day,
        period_table: Some(ParsedPeriodTable {
            source_id: 0,
            name: table_name.to_string(),
            nodes_per_day,
            time_json: built,
        }),
    })
}

/// "08:00" / "8:00" / "0800" → NaiveTime; 非法 None(:362-367)。
fn parse_hm_lenient(s: &str) -> Option<NaiveTime> {
    static R: LazyLock<Regex> = LazyLock::new(|| jregex(r"(\d{1,2}):?(\d{2})"));
    let m = R.captures(kotlin_trim(s)).ok().flatten()?;
    let h = kotlin_to_int(m.get(1)?.as_str())? as u32;
    let mi = kotlin_to_int(m.get(2)?.as_str())? as u32;
    if h <= 23 && mi <= 59 {
        NaiveTime::from_hms_opt(h, mi, 0)
    } else {
        None
    }
}

/// nodeTimes → timeJson(:712-721); LocalTime.toString 零秒省略(收割源全部整分)。
fn build_time_json(node_times: &BTreeMap<i32, (NaiveTime, NaiveTime)>) -> String {
    if node_times.is_empty() {
        return String::new();
    }
    let mut sb = String::from("[");
    for (n, (s, e)) in node_times {
        if sb.len() > 1 {
            sb.push(',');
        }
        sb.push_str(&format!(
            "{{\"node\":{n},\"start\":\"{}\",\"end\":\"{}\"}}",
            local_time_to_string(*s),
            local_time_to_string(*e)
        ));
    }
    sb.push(']');
    sb
}

/// java.time.LocalTime.toString: HH:mm(零秒省略)。
fn local_time_to_string(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn original_import_source(text: &str) -> String {
    (|| -> Option<String> {
        let root = parse_to_json_element(text).ok()?;
        root.check_object().ok()?;
        let ti = get_obj(root.get("tableInfo")).ok()??;
        prim_content_or_null(ti.get("importSourceJson"))
    })()
    .unwrap_or_default()
}

fn original_jw_school_source(text: &str) -> String {
    (|| -> Option<String> {
        let root = parse_to_json_element(text).ok()?;
        if let Some(ti) = get_obj(root.get("tableInfo")).ok()? {
            if let Some(s) = prim_content_or_null(ti.get("jwSchoolSourceJson")) {
                return Some(s);
            }
        }
        prim_content_or_null(root.get("jwSchoolSourceJson"))
    })()
    .unwrap_or_default()
}

/// WakeUp 分享文本(:248-282)。courseDetailJson URL 解码 → raw 数组; 否则 courses 数组。
fn parse_wakeup_share_text(
    text: &str,
    default_table_id: i64,
    source_text: &str,
) -> Result<ParseResult, ParseError> {
    let json_start = text
        .find('{')
        .ok_or_else(|| ParseError::Internal("找不到 JSON".into()))?;
    let root_val = parse_to_json_element(&text[json_start..]).map_err(ParseError::Internal)?;
    let root = get_obj(Some(&root_val))?
        .ok_or_else(|| ParseError::Internal("Element is not a JsonObject".into()))?;
    let name = prim_content_at(root.get("name")).unwrap_or_else(|| "导入的课表".into());
    let declared_start = prim_content_at(root.get("startDate")).or_else(|| {
        get_obj(root.get("tableInfo"))
            .ok()
            .flatten()
            .and_then(|ti| prim_content_at(ti.get("startDate")))
    });
    let start_date = declared_start.clone().unwrap_or_else(today_app);

    let courses = if let Some(encoded) = prim_content_at(root.get("courseDetailJson")) {
        let decoded = url_decode(&encoded)?;
        let arr_val = parse_to_json_element(&decoded).map_err(ParseError::Internal)?;
        let arr = get_arr(Some(&arr_val))?
            .ok_or_else(|| ParseError::Internal("Element is not a JsonArray".into()))?;
        parse_course_json_array_raw(arr, default_table_id)?
    } else {
        let ti_courses = get_obj(root.get("tableInfo"))?;
        let arr = get_arr(root.get("courses"))?
            .or(get_arr(ti_courses.and_then(|ti| ti.get("courses")))?)
            .ok_or_else(|| ParseError::Internal("找不到 courses 字段".into()))?;
        parse_course_json_array_raw(arr, default_table_id)?
    };

    let harvested = harvest_time_from_table_info(root, &name)?;
    let mut result = lossless(
        &name,
        &start_date,
        courses,
        &harvested.time_json,
        harvested.nodes_per_day,
        harvested.period_table,
    );
    result.undeclared = undeclared_fields(
        prim_content_at(root.get("name")).as_deref(),
        declared_start.as_deref(),
    );
    result.max_week = get_obj(root.get("tableInfo"))?
        .and_then(|ti| ti.get("maxWeek"))
        .and_then(KxValue::int_or_null)
        .unwrap_or(0);
    result.import_source_json = original_import_source(source_text);
    result.jw_school_source_json = original_jw_school_source(source_text);
    Ok(result)
}

/// WakeUp JSON(:380-438)。startDate 无 tableInfo 回退; timeList 非空可空课。
fn parse_wakeup_json(
    text: &str,
    default_table_id: i64,
    default_color: &str,
    source_text: &str,
) -> Result<ParseResult, ParseError> {
    let root_val = parse_to_json_element(text).map_err(ParseError::Internal)?;
    let root = get_obj(Some(&root_val))?
        .ok_or_else(|| ParseError::Internal("Element is not a JsonObject".into()))?;
    let name = prim_content_at(root.get("name")).unwrap_or_else(|| "导入的课表".into());
    let declared_start = prim_content_at(root.get("startDate"));
    let start_date = declared_start.clone().unwrap_or_else(today_app);
    let table_info = get_obj(root.get("tableInfo"))?;
    let empty_courses: &[KxValue] = &[];
    let arr = match get_arr(root.get("courses"))? {
        Some(a) => a,
        None => {
            let time_list_nonempty = table_info
                .and_then(|ti| get_arr(ti.get("timeList")).ok().flatten())
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            if time_list_nonempty {
                empty_courses
            } else {
                return Err(ParseError::Internal("找不到 courses 数组".into()));
            }
        }
    };

    let mut courses = Vec::with_capacity(arr.len());
    for el in arr {
        let obj = get_obj(Some(el))?
            .ok_or_else(|| ParseError::Internal("Element is not a JsonObject".into()))?;
        let own_start = prim_content_or_null(obj.get("startTime"));
        let own_end = prim_content_or_null(obj.get("endTime"));
        let own_time = own_start
            .as_deref()
            .map(|s| !kotlin_is_blank(s))
            .unwrap_or(false)
            && own_end
                .as_deref()
                .map(|s| !kotlin_is_blank(s))
                .unwrap_or(false);
        let course_name = prim_content_at(obj.get("name"))
            .or_else(|| prim_content_at(obj.get("courseName")))
            .unwrap_or_else(|| "未命名".into());
        let fixed_date =
            prim_content_or_null(obj.get("fixedDate")).and_then(|v| strict_iso_date(&v));
        let room = prim_content_at(obj.get("position"))
            .or_else(|| prim_content_at(obj.get("room")))
            .unwrap_or_default();
        let selected = prim_content_or_null(obj.get("selectedWeeks")).unwrap_or_default();
        let selected_weeks =
            encode_selected_weeks(&decode_selected_weeks(&selected).unwrap_or_default());
        courses.push(Course {
            id: 0,
            group_id: String::new(),
            table_id: default_table_id,
            course_name,
            fixed_date,
            teacher: prim_content_at(obj.get("teacher")).unwrap_or_default(),
            room,
            note: prim_content_at(obj.get("note")).unwrap_or_default(),
            day: obj.get("day").map(int_or_zero).unwrap_or(1),
            start_node: obj.get("startNode").map(int_or_zero).unwrap_or(1),
            step: obj.get("step").map(int_or_zero).unwrap_or(1),
            start_week: obj.get("startWeek").map(int_or_zero).unwrap_or(1),
            end_week: obj.get("endWeek").map(int_or_zero).unwrap_or(16),
            week_type: obj.get("type").map(int_or_zero).unwrap_or(0),
            selected_weeks,
            color: prim_content_at(obj.get("color")).unwrap_or_else(|| default_color.to_string()),
            own_time,
            start_time: if own_time {
                own_start.unwrap()
            } else {
                String::new()
            },
            end_time: if own_time {
                own_end.unwrap()
            } else {
                String::new()
            },
            ..Course::default()
        });
    }

    let harvested = harvest_time_from_table_info(root, &name)?;
    let mut result = lossless(
        &name,
        &start_date,
        courses,
        &harvested.time_json,
        harvested.nodes_per_day,
        harvested.period_table,
    );
    result.undeclared = undeclared_fields(
        prim_content_at(root.get("name")).as_deref(),
        declared_start.as_deref(),
    );
    result.max_week = table_info
        .and_then(|ti| ti.get("maxWeek"))
        .and_then(KxValue::int_or_null)
        .unwrap_or(0);
    result.import_source_json = original_import_source(source_text);
    result.jw_school_source_json = original_jw_school_source(source_text);
    Ok(result)
}

/// raw 数组路径(:445-479): room 只读 position、note 恒空、color 恒默认。
fn parse_course_json_array_raw(arr: &[KxValue], table_id: i64) -> Result<Vec<Course>, ParseError> {
    let mut courses = Vec::with_capacity(arr.len());
    for el in arr {
        let obj = get_obj(Some(el))?
            .ok_or_else(|| ParseError::Internal("Element is not a JsonObject".into()))?;
        let own_start = prim_content_or_null(obj.get("startTime"));
        let own_end = prim_content_or_null(obj.get("endTime"));
        let own_time = own_start
            .as_deref()
            .map(|s| !kotlin_is_blank(s))
            .unwrap_or(false)
            && own_end
                .as_deref()
                .map(|s| !kotlin_is_blank(s))
                .unwrap_or(false);
        let course_name = prim_content_at(obj.get("name"))
            .or_else(|| prim_content_at(obj.get("courseName")))
            .unwrap_or_else(|| "未命名".into());
        let fixed_date =
            prim_content_or_null(obj.get("fixedDate")).and_then(|v| strict_iso_date(&v));
        let selected = prim_content_or_null(obj.get("selectedWeeks")).unwrap_or_default();
        let selected_weeks =
            encode_selected_weeks(&decode_selected_weeks(&selected).unwrap_or_default());
        courses.push(Course {
            id: 0,
            group_id: String::new(),
            table_id,
            course_name,
            fixed_date,
            teacher: prim_content_at(obj.get("teacher")).unwrap_or_default(),
            room: prim_content_at(obj.get("position")).unwrap_or_default(),
            note: String::new(),
            day: obj.get("day").map(int_or_zero).unwrap_or(1),
            start_node: obj.get("startNode").map(int_or_zero).unwrap_or(1),
            step: obj.get("step").map(int_or_zero).unwrap_or(1),
            start_week: obj.get("startWeek").map(int_or_zero).unwrap_or(1),
            end_week: obj.get("endWeek").map(int_or_zero).unwrap_or(16),
            week_type: obj.get("type").map(int_or_zero).unwrap_or(0),
            selected_weeks,
            color: prim_content_at(obj.get("color")).unwrap_or_else(|| AUTO_COLOR.to_string()),
            own_time,
            start_time: if own_time {
                own_start.unwrap()
            } else {
                String::new()
            },
            end_time: if own_time {
                own_end.unwrap()
            } else {
                String::new()
            },
            ..Course::default()
        });
    }
    Ok(courses)
}

// ---- ICS(ScheduleParser.kt:497-882) ----

struct IcsEvent {
    name: String,
    day: i32,
    start_node: i32,
    step: i32,
    teacher: String,
    room: String,
    first_date: NaiveDate,
    last_date: NaiveDate,
    interval: i32,
    own_start: String,
    own_end: String,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct SlotKey {
    name: String,
    day: i32,
    node: i32,
    step: i32,
    teacher: String,
}

struct NeuBlock {
    start: NaiveTime,
    end: NaiveTime,
    node_count: i32,
    first_node: i32,
}

impl NeuBlock {
    fn last_node(&self) -> i32 {
        self.first_node + self.node_count - 1
    }
}

fn parse_ics(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    static NEU_PRODID: LazyLock<Regex> =
        LazyLock::new(|| jregex("(?im)^PRODID:.*NEU_Wisedu2Wakeup"));
    let is_neu = NEU_PRODID.is_match(text).unwrap_or(false);
    let header = text.split("BEGIN:VEVENT").next().unwrap_or("");
    let calendar_name = extract_ics_field(header, "X-WR-CALNAME").filter(|name| !name.is_empty());
    let neu_blocks = if is_neu {
        analyze_neu_blocks(text)
    } else {
        Vec::new()
    };
    let mut node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();
    let mut events: Vec<IcsEvent> = Vec::new();

    for raw in text.split("BEGIN:VEVENT").skip(1) {
        let block = match raw.find("END:VEVENT") {
            Some(end) if end > 0 => &raw[..end],
            _ => raw,
        };
        let Some(summary) = extract_ics_field(block, "SUMMARY") else {
            continue;
        };
        let location = extract_ics_field(block, "LOCATION").unwrap_or_default();
        let description = extract_ics_field(block, "DESCRIPTION").unwrap_or_default();
        let desc_lines: Vec<&str> = description.split("\\n").collect();

        let teacher = if desc_lines.len() >= 3 {
            kotlin_trim(desc_lines[2]).to_string()
        } else if let Some(rest) = description.strip_prefix("老师：") {
            kotlin_trim(rest).to_string()
        } else if let Some(rest) = description.strip_prefix("老师:") {
            kotlin_trim(rest).to_string()
        } else {
            String::new()
        };
        let room = if desc_lines.len() >= 2 && !kotlin_is_blank(desc_lines[1]) {
            kotlin_trim(desc_lines[1]).to_string()
        } else if !kotlin_is_blank(&location)
            && !kotlin_is_blank(&teacher)
            && location.ends_with(&teacher)
        {
            kotlin_trim(&location[..location.len() - teacher.len()]).to_string()
        } else {
            location.clone()
        };

        // issue#55: Sleepy 自家 ICS 的 ownTime 时间行, 基线(:539-544)只读 descLines[3]:
        // 布局 [0]=第X-Y节 [1]=教室 [2]=教师 [3]=HH:mm-HH:mm(ownTime 时)。
        // 缺陷保留: exportIcs 教室/教师缺任一时时间行落 [1]/[2], 基线读不到 → 丢 ownTime;
        // 第三方教室/教师行含钟点对也不会误判。WakeUp 原生 DESCRIPTION 无钟点对不受影响。
        static OWN_LINE: LazyLock<Regex> =
            LazyLock::new(|| jregex(r"(\d{1,2}:\d{2})-(\d{1,2}:\d{2})"));
        let own_match = desc_lines
            .get(3)
            .and_then(|l| OWN_LINE.captures(kotlin_trim(l)).ok().flatten());
        let own_start = own_match
            .as_ref()
            .and_then(|m| m.get(1))
            .map(|g| g.as_str().to_string())
            .unwrap_or_default();
        let own_end = own_match
            .as_ref()
            .and_then(|m| m.get(2))
            .map(|g| g.as_str().to_string())
            .unwrap_or_default();

        let Some(day) = extract_ics_day_of_week(block) else {
            continue;
        };
        let Some(dtstart) = extract_ics_date(block) else {
            continue;
        };
        let explicit_node = extract_ics_node(&description);
        let Some((start_node, step)) = explicit_node.or_else(|| {
            if is_neu {
                neu_span_for(&neu_blocks, block)
            } else {
                extract_ics_time(block)
            }
        }) else {
            continue;
        };

        if !is_neu {
            harvest_node_times(block, start_node, step, &mut node_times);
        }

        let rrule = extract_ics_field(block, "RRULE").unwrap_or_default();
        let interval = if rrule.contains("INTERVAL=2") { 2 } else { 1 };
        static UNTIL: LazyLock<Regex> = LazyLock::new(|| jregex(r"UNTIL=(\d{8})"));
        let until_date = UNTIL
            .captures(&rrule)
            .ok()
            .flatten()
            .and_then(|m| m.get(1))
            .and_then(|g| parse_ics_date(g.as_str()))
            .unwrap_or(dtstart);
        let delta_days = (until_date - dtstart).num_days();
        let last_occurrence = dtstart + chrono::Duration::days(delta_days - delta_days % 7);

        events.push(IcsEvent {
            name: summary,
            day,
            start_node,
            step,
            teacher,
            room,
            first_date: dtstart,
            last_date: last_occurrence,
            interval,
            own_start,
            own_end,
        });
    }

    if events.is_empty() {
        return Ok(lossless(
            "导入的 ICS 课表",
            &today_app(),
            Vec::new(),
            "",
            0,
            None,
        ));
    }

    let anchor = monday_of(events.iter().map(|e| e.first_date).min().unwrap());
    let week_of = |d: NaiveDate| ((d - anchor).num_days() / 7) as i32 + 1;

    let mut groups: IndexMap<SlotKey, Vec<(i32, i32, String)>> = IndexMap::new();
    let mut group_interval: HashMap<SlotKey, i32> = HashMap::new();
    let mut group_own_time: HashMap<SlotKey, (String, String)> = HashMap::new();
    for e in &events {
        let key = SlotKey {
            name: e.name.clone(),
            day: e.day,
            node: e.start_node,
            step: e.step,
            teacher: e.teacher.clone(),
        };
        groups.entry(key.clone()).or_default().push((
            week_of(e.first_date),
            week_of(e.last_date),
            e.room.clone(),
        ));
        group_interval.insert(key.clone(), e.interval);
        if !kotlin_is_blank(&e.own_start) && !kotlin_is_blank(&e.own_end) {
            group_own_time
                .entry(key)
                .or_insert_with(|| (e.own_start.clone(), e.own_end.clone()));
        }
    }

    let mut courses: Vec<Course> = Vec::new();
    for (key, chunks) in &groups {
        let mut sorted = chunks.clone();
        sorted.sort();
        let interval = *group_interval.get(key).unwrap_or(&1);
        let own = group_own_time.get(key);
        let mut emit = |start_week: i32, end_week: i32, week_type: i32, room: &str| {
            courses.push(Course {
                id: 0,
                group_id: String::new(),
                table_id: default_table_id,
                course_name: key.name.clone(),
                teacher: key.teacher.clone(),
                room: room.to_string(),
                note: String::new(),
                day: key.day,
                start_node: key.node,
                step: key.step,
                start_week,
                end_week,
                week_type,
                color: default_color.to_string(),
                own_time: own.is_some(),
                start_time: own.map(|o| o.0.clone()).unwrap_or_default(),
                end_time: own.map(|o| o.1.clone()).unwrap_or_default(),
                ..Course::default()
            });
        };

        let spans: Vec<(i32, i32)> = sorted.iter().map(|c| (c.0, c.1)).collect();
        let contiguous = spans.windows(2).all(|w| w[1].0 - w[0].1 == 1);
        let all_single_same_parity_spaced2 = || -> bool {
            if spans.iter().any(|s| s.0 != s.1) {
                return false;
            }
            let starts: Vec<i32> = spans.iter().map(|s| s.0).collect();
            let parity: std::collections::BTreeSet<i32> = starts.iter().map(|s| s % 2).collect();
            if parity.len() != 1 {
                return false;
            }
            starts.windows(2).all(|w| w[1] - w[0] == 2)
        };

        if spans.len() == 1 {
            emit(spans[0].0, spans[0].1, 0, &sorted[0].2);
        } else if contiguous {
            emit(
                spans.first().unwrap().0,
                spans.last().unwrap().1,
                0,
                &sorted[0].2,
            );
        } else if interval == 2 || all_single_same_parity_spaced2() {
            let start_w = spans.first().unwrap().0;
            emit(
                start_w,
                spans.last().unwrap().0,
                if start_w % 2 == 1 { 1 } else { 2 },
                &sorted[0].2,
            );
        } else {
            let mut cur_room: Option<String> = None;
            let mut cur_start = 0;
            let mut cur_end = 0;
            for (a, b, r) in &sorted {
                if cur_room.as_deref() == Some(r.as_str()) && *a <= cur_end + 1 {
                    cur_end = cur_end.max(*b);
                } else {
                    if let Some(room) = &cur_room {
                        emit(cur_start, cur_end, 0, room);
                    }
                    cur_room = Some(r.clone());
                    cur_start = *a;
                    cur_end = *b;
                }
            }
            if let Some(room) = &cur_room {
                emit(cur_start, cur_end, 0, room);
            }
        }
    }

    let time_map = if is_neu {
        build_neu_timetable(&neu_blocks)
    } else {
        node_times
    };
    let nodes_per_day = time_map.keys().next_back().copied().unwrap_or(0);
    let anchor_text = anchor.format("%Y-%m-%d").to_string();
    let mut result = lossless(
        calendar_name.as_deref().unwrap_or("导入的 ICS 课表"),
        &anchor_text,
        courses,
        &build_time_json(&time_map),
        nodes_per_day,
        None,
    );
    result.undeclared = undeclared_fields(calendar_name.as_deref(), Some(&anchor_text));
    Ok(result)
}

/// 逐事件收割节次边界(:683-709)。
fn harvest_node_times(
    block: &str,
    start_node: i32,
    step: i32,
    out: &mut BTreeMap<i32, (NaiveTime, NaiveTime)>,
) {
    let Some(dtstart) = extract_ics_field(block, "DTSTART") else {
        return;
    };
    let Some(dtend) = extract_ics_field(block, "DTEND") else {
        return;
    };
    let Some(start) = parse_ics_time_of_day(&time_part(&dtstart)) else {
        return;
    };
    let Some(end) = parse_ics_time_of_day(&time_part(&dtend)) else {
        return;
    };
    if !(start < end) {
        return;
    }
    let end_node = start_node + step - 1;
    if step <= 2 {
        for n in start_node..=end_node {
            let prev = out.get(&n).copied();
            let s = if n == start_node {
                start
            } else {
                prev.map(|p| p.0).unwrap_or(start)
            };
            let e = if n == end_node {
                end
            } else {
                prev.map(|p| p.1).unwrap_or(end)
            };
            out.insert(n, (s, e));
        }
    } else {
        let prev_first = out.get(&start_node).copied();
        let prev_last = out.get(&end_node).copied();
        out.insert(start_node, (start, prev_first.map(|p| p.1).unwrap_or(end)));
        out.insert(end_node, (prev_last.map(|p| p.0).unwrap_or(start), end));
    }
}

/// substringAfter("T").take(6): 无 T → 整串前 6 位(与 Kotlin 语义一致)。
fn time_part(dt: &str) -> String {
    let after = dt.split_once('T').map(|(_, t)| t).unwrap_or(dt);
    after.chars().take(6).collect()
}

fn parse_ics_date(s: &str) -> Option<NaiveDate> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 8 {
        return None;
    }
    let y: String = chars[..4].iter().collect();
    let m: String = chars[4..6].iter().collect();
    let d: String = chars[6..8].iter().collect();
    NaiveDate::from_ymd_opt(
        kotlin_to_int(&y)?,
        kotlin_to_int(&m)? as u32,
        kotlin_to_int(&d)? as u32,
    )
}

fn extract_ics_date(block: &str) -> Option<NaiveDate> {
    let dtstart = extract_ics_field(block, "DTSTART")?;
    let date_str: String = dtstart
        .split('T')
        .next()
        .unwrap_or("")
        .chars()
        .take(8)
        .collect();
    parse_ics_date(&date_str)
}

fn extract_ics_node(description: &str) -> Option<(i32, i32)> {
    static R: LazyLock<Regex> = LazyLock::new(|| jregex(r"第\s*(\d+)\s*[-–]\s*(\d+)\s*节"));
    let m = R.captures(description).ok().flatten()?;
    let a = kotlin_to_int(m.get(1)?.as_str())?;
    let b = kotlin_to_int(m.get(2)?.as_str())?;
    if a < 1 || b < a {
        return None;
    }
    Some((a, b - a + 1))
}

/// ICS 字段抽取(:742-748): 折行(下一行空格开头)合并, 去 "\n " 再 trim。
fn extract_ics_field(block: &str, name: &str) -> Option<String> {
    let pattern = format!("(?m)^{name}(?:;[^:]*)?:(.*(?:\\n .*)*)");
    let re = Regex::new(&pattern).ok()?;
    let m = re.captures(block).ok().flatten()?;
    let raw = m.get(1)?.as_str();
    Some(kotlin_trim(&raw.replace("\n ", "")).to_string())
}

fn analyze_neu_blocks(text: &str) -> Vec<NeuBlock> {
    let mut shapes: Vec<(NaiveTime, NaiveTime)> = Vec::new();
    for raw in text.split("BEGIN:VEVENT").skip(1) {
        let block = match raw.find("END:VEVENT") {
            Some(end) if end > 0 => &raw[..end],
            _ => raw,
        };
        let start =
            extract_ics_field(block, "DTSTART").and_then(|v| parse_ics_time_of_day(&time_part(&v)));
        let finish =
            extract_ics_field(block, "DTEND").and_then(|v| parse_ics_time_of_day(&time_part(&v)));
        if let (Some(s), Some(e)) = (start, finish) {
            if s < e {
                shapes.push((s, e));
            }
        }
    }
    let mut start_times: Vec<NaiveTime> = shapes.iter().map(|s| s.0).collect();
    start_times.sort();
    start_times.dedup();
    let mut acc = 1;
    let mut blocks = Vec::new();
    for s in start_times {
        let end = shapes
            .iter()
            .filter(|sh| sh.0 == s)
            .map(|sh| sh.1)
            .min()
            .unwrap();
        let minutes = (end - s).num_minutes() as f64;
        let node_count = (java_round(minutes / 50.0) as i32).max(1);
        blocks.push(NeuBlock {
            start: s,
            end,
            node_count,
            first_node: acc,
        });
        acc += node_count;
    }
    blocks
}

fn neu_span_for(blocks: &[NeuBlock], block: &str) -> Option<(i32, i32)> {
    let dtstart = extract_ics_field(block, "DTSTART")?;
    let dtend = extract_ics_field(block, "DTEND")?;
    let start = parse_ics_time_of_day(&time_part(&dtstart))?;
    let end = parse_ics_time_of_day(&time_part(&dtend))?;
    let i = blocks.iter().position(|b| b.start == start)?;
    let b = &blocks[i];
    if let Some(j) = blocks.iter().position(|blk| blk.end == end) {
        if j > i {
            return Some((b.first_node, blocks[j].last_node() - b.first_node + 1));
        }
    }
    let per_node = (b.end - b.start).num_minutes() as f64 / b.node_count as f64;
    let step = (java_round((end - start).num_minutes() as f64 / per_node) as i32).max(1);
    Some((b.first_node, step))
}

fn build_neu_timetable(blocks: &[NeuBlock]) -> BTreeMap<i32, (NaiveTime, NaiveTime)> {
    let mut out = BTreeMap::new();
    for b in blocks {
        let start_sec = b.start.hour() as f64 * 3600.0
            + b.start.minute() as f64 * 60.0
            + b.start.second() as f64;
        let end_sec =
            b.end.hour() as f64 * 3600.0 + b.end.minute() as f64 * 60.0 + b.end.second() as f64;
        let per_node_sec = (end_sec - start_sec) / b.node_count as f64;
        for k in 0..b.node_count {
            let s = trunc_to_minute(java_round(start_sec + k as f64 * per_node_sec));
            let e = trunc_to_minute(java_round(start_sec + (k + 1) as f64 * per_node_sec));
            out.insert(b.first_node + k, (s, e));
        }
    }
    out
}

fn trunc_to_minute(sec: i64) -> NaiveTime {
    let sec = (sec / 60) * 60;
    NaiveTime::from_num_seconds_from_midnight_opt(sec as u32, 0).unwrap()
}

fn extract_ics_time(block: &str) -> Option<(i32, i32)> {
    let dtstart = extract_ics_field(block, "DTSTART")?;
    let dtend = extract_ics_field(block, "DTEND")?;
    let start = parse_ics_time_of_day(&time_part(&dtstart))?;
    let end = parse_ics_time_of_day(&time_part(&dtend))?;
    let start_min = start.hour() as i32 * 60 + start.minute() as i32;
    let end_min = end.hour() as i32 * 60 + end.minute() as i32;
    let duration = end_min - start_min;
    let start_node = ((start_min - 480 + 10) / 50) + 1;
    let step = (java_round(duration as f64 / 50.0) as i32).max(1);
    Some((start_node.max(1), step))
}

/// LocalTime.of(substring(0,2).toInt(), substring(2,4).toInt()): 只取 HHmm, 秒忽略。
fn parse_ics_time_of_day(s: &str) -> Option<NaiveTime> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 4 {
        return None;
    }
    let h: String = chars[..2].iter().collect();
    let m: String = chars[2..4].iter().collect();
    NaiveTime::from_hms_opt(kotlin_to_int(&h)? as u32, kotlin_to_int(&m)? as u32, 0)
}

fn extract_ics_day_of_week(block: &str) -> Option<i32> {
    if let Some(dtstart) = extract_ics_field(block, "DTSTART") {
        let date_str: String = dtstart
            .split('T')
            .next()
            .unwrap_or("")
            .chars()
            .take(8)
            .collect();
        if date_str.chars().count() == 8 {
            if let Some(date) = parse_ics_date(&date_str) {
                let dow = date.weekday().number_from_monday() as i32;
                if (1..=7).contains(&dow) {
                    return Some(dow);
                }
            }
        }
    }
    let rrule = extract_ics_field(block, "RRULE")?;
    static BYDAY: LazyLock<Regex> = LazyLock::new(|| Regex::new("BYDAY=([A-Z]{2})").unwrap());
    let m = BYDAY.captures(&rrule).ok().flatten()?;
    match m.get(1)?.as_str() {
        "MO" => Some(1),
        "TU" => Some(2),
        "WE" => Some(3),
        "TH" => Some(4),
        "FR" => Some(5),
        "SA" => Some(6),
        "SU" => Some(7),
        _ => None,
    }
}

// ---- 纯文本(ScheduleParser.kt:899-1039 + :39-95) ----

const SP: &str = "[ \\t\\n\\x0B\\f\\r]";

/// 作息行正则(:45-49), 手写展开(\s 在字符类内)。
fn time_table_regex() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            "^{SP}*(?:时间表|节次|第)?{SP}*([0-9]{{1,2}})(?:{SP}*[-–]{SP}*([0-9]{{1,2}}))?{SP}*节?{SP}*[\\s:：]*{SP}*([0-9]{{1,2}}):([0-9]{{2}}){SP}*[-–~～至 \\t\\n\\x0B\\f\\r]+{SP}*([0-9]{{1,2}}):([0-9]{{2}}){SP}*$"
        ))
        .unwrap()
    });
    &R
}

/// TIME 块标识(:56-61): SLEEPY-TIME-BEGIN/END, 与主标识同规格宽松匹配。
fn time_marker_regex(kind: &str) -> Regex {
    Regex::new(&format!(
        "(?i)[<{{(]{{2,4}}{SP}*SLEEPY{SP}*[-_ ]?{SP}*TIME{SP}*[-_ ]?{SP}*{kind}{SP}*[>}})]{{2,4}}"
    ))
    .unwrap()
}

/// 切出作息块(:70-87)。返回 (剩余文本, 作息块文本)。
fn extract_time_block(text: &str) -> (String, String) {
    let begin_re = time_marker_regex("begin");
    let Some(begin) = begin_re.find(text).ok().flatten() else {
        return (text.to_string(), String::new());
    };
    let after_begin = &text[begin.end()..];
    let end_re = time_marker_regex("end");
    if let Some(end) = end_re.find(after_begin).ok().flatten() {
        let block = &after_begin[..end.start()];
        let rest = &after_begin[end.end()..];
        return (rest.to_string(), block.to_string());
    }
    // TIME-END 缺失: 吞连续作息行(含空行), 首个非作息行起归还正文
    let lines = java_lines(after_begin);
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if kotlin_is_blank(l) || time_table_regex().is_match(kotlin_trim(l)).unwrap_or(false) {
            i += 1;
        } else {
            break;
        }
    }
    let rest = lines[i..].join("\n");
    let block = lines[..i]
        .iter()
        .filter(|l| !kotlin_is_blank(l))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    (rest, block)
}

/// "08:00-09:35" / "~" / 空格分隔 → 时间对; 非法 None(:90-95)。
fn parse_time_range(s: &str) -> Option<(NaiveTime, NaiveTime)> {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            "([0-9]{{1,2}}):([0-9]{{2}}){SP}*[-–~～至 \\t\\n\\x0B\\f\\r]+{SP}*([0-9]{{1,2}}):([0-9]{{2}})"
        ))
        .unwrap()
    });
    let m = R.captures(s).ok().flatten()?;
    let st = NaiveTime::from_hms_opt(
        kotlin_to_int(m.get(1)?.as_str())? as u32,
        kotlin_to_int(m.get(2)?.as_str())? as u32,
        0,
    )?;
    let et = NaiveTime::from_hms_opt(
        kotlin_to_int(m.get(3)?.as_str())? as u32,
        kotlin_to_int(m.get(4)?.as_str())? as u32,
        0,
    )?;
    if st < et {
        Some((st, et))
    } else {
        None
    }
}

fn fmt_own_time(t: NaiveTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

fn sort_range(p: (i32, i32)) -> (i32, i32) {
    if p.0 <= p.1 {
        p
    } else {
        (p.1, p.0)
    }
}

/// 区间解析(:1028-1039): '-'/'~'/'至' 切分; 1 段 trim 后单值, 2 段直接严格整数。
fn parse_range(s: &str) -> Option<(i32, i32)> {
    let parts: Vec<&str> = s.split(['-', '~', '至']).collect();
    if parts.len() == 1 {
        let n = kotlin_to_int(kotlin_trim(parts[0]))?;
        return Some((n, n));
    }
    if parts.len() != 2 {
        return None;
    }
    Some((kotlin_to_int(parts[0])?, kotlin_to_int(parts[1])?))
}

fn parse_week_ranges(s: &str) -> Vec<(i32, i32)> {
    if kotlin_is_blank(s) {
        return Vec::new();
    }
    let mut result = Vec::new();
    for part in s.split([',', '，', ';', '；']) {
        let t = kotlin_trim(part);
        if t.is_empty() {
            continue;
        }
        if let Some(pair) = parse_range(t) {
            result.push(pair);
        }
    }
    result
}

/// "星期" 列(:1247-1261): 数字 1..7 / 含周 + 汉字 / mon..sun 前缀。
fn parse_day_col(s: &str) -> Option<i32> {
    let t = kotlin_trim(s).to_lowercase();
    if t.is_empty() {
        return None;
    }
    if let Some(n) = kotlin_to_int(&t) {
        if (1..=7).contains(&n) {
            return Some(n);
        }
    }
    if t.contains('周') {
        for (k, v) in [
            ("一", 1),
            ("二", 2),
            ("三", 3),
            ("四", 4),
            ("五", 5),
            ("六", 6),
            ("日", 7),
            ("天", 7),
        ] {
            if t.contains(k) {
                return Some(v);
            }
        }
    }
    for (k, v) in [
        ("mon", 1),
        ("tue", 2),
        ("wed", 3),
        ("thu", 4),
        ("fri", 5),
        ("sat", 6),
        ("sun", 7),
    ] {
        if t.starts_with(k) {
            return Some(v);
        }
    }
    None
}

/// "类型" 列(:1267-1276): 空/未知 → 3, 保护单次实验不被误标每周。
pub fn parse_type(s: &str) -> i32 {
    let t = kotlin_trim(s).to_lowercase();
    if t.is_empty() {
        return 3;
    }
    if t == "0" || t == "每周" || t == "每周都上" {
        return 0;
    }
    if t.contains('单') || t == "1" || t == "odd" {
        return 1;
    }
    if t.contains('双') || t == "2" || t == "even" {
        return 2;
    }
    if t == "3" || t.contains("自定义") || t.contains("按周次") {
        return 3;
    }
    3
}

fn parse_simple_text(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    let mut courses: Vec<Course> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();

    let (course_text, time_block) = extract_time_block(text);
    let mut time_block_dropped: Vec<String> = Vec::new();
    for tl in java_lines(&time_block) {
        if kotlin_is_blank(tl) {
            continue;
        }
        let Some(tt) = time_table_regex().captures(tl).ok().flatten() else {
            time_block_dropped.push(take_chars(kotlin_trim(tl), 40));
            continue;
        };
        let start_node = tt.get(1).and_then(|g| kotlin_to_int(g.as_str()));
        let end_node = tt
            .get(2)
            .and_then(|g| kotlin_to_int(g.as_str()))
            .or(start_node);
        let st = tt
            .get(3)
            .and_then(|g| kotlin_to_int(g.as_str()))
            .zip(tt.get(4).and_then(|g| kotlin_to_int(g.as_str())))
            .and_then(|(h, m)| NaiveTime::from_hms_opt(h as u32, m as u32, 0));
        let et = tt
            .get(5)
            .and_then(|g| kotlin_to_int(g.as_str()))
            .zip(tt.get(6).and_then(|g| kotlin_to_int(g.as_str())))
            .and_then(|(h, m)| NaiveTime::from_hms_opt(h as u32, m as u32, 0));
        match (start_node, end_node, st, et) {
            (Some(sn), Some(en), Some(st), Some(et)) if en >= sn && st < et => {
                for node in sn..=en {
                    node_times.insert(node, (st, et));
                }
            }
            _ => time_block_dropped.push(take_chars(kotlin_trim(tl), 40)),
        }
    }

    static SEP_ROW: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!("^\\|?[{SP}|:-]+\\|?$")).unwrap());
    static PIPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{SP}*\\|{SP}*")).unwrap());
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{SP}+|，")).unwrap());

    for raw in java_lines(&course_text) {
        if kotlin_is_blank(raw) || raw.starts_with('#') {
            continue;
        }
        if let Some(tt) = time_table_regex().captures(raw).ok().flatten() {
            let Some(start_node) = tt.get(1).and_then(|g| kotlin_to_int(g.as_str())) else {
                continue;
            };
            let end_node = tt
                .get(2)
                .and_then(|g| kotlin_to_int(g.as_str()))
                .unwrap_or(start_node);
            let st = tt
                .get(3)
                .and_then(|g| kotlin_to_int(g.as_str()))
                .zip(tt.get(4).and_then(|g| kotlin_to_int(g.as_str())))
                .and_then(|(h, m)| NaiveTime::from_hms_opt(h as u32, m as u32, 0));
            let et = tt
                .get(5)
                .and_then(|g| kotlin_to_int(g.as_str()))
                .zip(tt.get(6).and_then(|g| kotlin_to_int(g.as_str())))
                .and_then(|(h, m)| NaiveTime::from_hms_opt(h as u32, m as u32, 0));
            if let (Some(st), Some(et)) = (st, et) {
                if end_node >= start_node && st < et {
                    for node in start_node..=end_node {
                        node_times.insert(node, (st, et));
                    }
                }
            }
            continue;
        }
        let mut line = kotlin_trim(raw).to_string();
        if SEP_ROW.is_match(&line).unwrap_or(false) {
            continue;
        }
        if line.starts_with('|') || line.ends_with('|') {
            line = PIPE.replace_all(line.trim_matches('|'), "\t").to_string();
        }
        line = kotlin_trim(&line.replace("**", "").replace('`', "")).to_string();

        let parts: Vec<String> = SPLIT
            .split(&line)
            .flatten()
            .map(|p| kotlin_trim(p).to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() < 6 {
            if !line.is_empty() {
                dropped.push(take_chars(&line, 40));
            }
            continue;
        }
        let name = parts[0].clone();
        let teacher = parts[1].clone();
        let room = parts[2].clone();
        let Some(day) = kotlin_to_int(kotlin_trim(&parts[3]))
            .or_else(|| parse_day_col(&parts[3]))
            .map(|d| d.clamp(1, 7))
        else {
            dropped.push(take_chars(&line, 40));
            continue;
        };
        let Some((node_start, node_end)) = parse_range(&parts[4]).map(sort_range) else {
            dropped.push(take_chars(&line, 40));
            continue;
        };
        let step = (node_end - node_start + 1).max(1);
        let Some((start_week, end_week)) = parse_range(&parts[5]).map(sort_range) else {
            dropped.push(take_chars(&line, 40));
            continue;
        };
        let week_type = parts.get(6).map(|t| parse_type(t)).unwrap_or(3);
        let extra7 = parts.get(7).cloned().unwrap_or_default();
        let extra8 = parts.get(8).cloned().unwrap_or_default();
        let own_pair = if !kotlin_is_blank(&extra8) {
            parse_time_range(&format!("{extra7}-{extra8}"))
        } else if extra7.contains(':') {
            parse_time_range(&extra7)
        } else {
            None
        };
        let row_own_time = own_pair.is_some();
        courses.push(Course {
            id: 0,
            group_id: String::new(),
            table_id: default_table_id,
            course_name: name,
            teacher,
            room,
            day,
            start_node: node_start,
            step,
            start_week,
            end_week,
            week_type,
            color: default_color.to_string(),
            own_time: row_own_time,
            start_time: own_pair.map(|p| fmt_own_time(p.0)).unwrap_or_default(),
            end_time: own_pair.map(|p| fmt_own_time(p.1)).unwrap_or_default(),
            ..Course::default()
        });
    }

    if courses.is_empty() {
        return Err(ParseError::Internal("未能解析任何课程".into()));
    }
    let nodes_per_day = node_times.keys().next_back().copied().unwrap_or(0);
    let mut result = lossless(
        "导入的课表",
        &today_app(),
        courses,
        &build_time_json(&node_times),
        nodes_per_day,
        None,
    );
    dropped.extend(time_block_dropped);
    result.dropped_lines = dropped;
    result.undeclared = undeclared_fields(None, None);
    Ok(result)
}

fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// ---- CSV(ScheduleParser.kt:1059-1244) ----

/// CSV 状态机(:1214-1244): "" 转义、\r 跳过、尾部 flush。
fn parse_csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut sb = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            if c == '"' && i + 1 < chars.len() && chars[i + 1] == '"' {
                sb.push('"');
                i += 2;
            } else if c == '"' {
                in_quotes = false;
                i += 1;
            } else {
                sb.push(c);
                i += 1;
            }
        } else {
            match c {
                '"' => {
                    in_quotes = true;
                    i += 1;
                }
                ',' => {
                    cur.push(std::mem::take(&mut sb));
                    i += 1;
                }
                '\n' => {
                    cur.push(std::mem::take(&mut sb));
                    rows.push(std::mem::take(&mut cur));
                    i += 1;
                }
                '\r' => i += 1,
                _ => {
                    sb.push(c);
                    i += 1;
                }
            }
        }
    }
    if !sb.is_empty() || !cur.is_empty() {
        cur.push(sb);
        rows.push(cur);
    }
    rows
}

/// findCol(:1066-1072): 按 key 序在 header(已 trim+lowercase)里 contains。
fn find_col(header: &[String], keys: &[&str]) -> Option<usize> {
    for k in keys {
        let idx = header.iter().position(|h| h.contains(&k.to_lowercase()));
        if let Some(idx) = idx {
            return Some(idx);
        }
    }
    None
}

fn cell(row: &[String], idx: Option<usize>) -> String {
    idx.and_then(|i| row.get(i))
        .map(|s| kotlin_trim(s).to_string())
        .unwrap_or_default()
}

const OWN_TIME_KEYS: &[&str] = &[
    "自定义时间",
    "非标准时间",
    "自訂時間",
    "非標準時間",
    "自定義時間",
    "own time",
    "owntime",
    "custom time",
];
const TIME_START_KEYS: &[&str] = &[
    "开始时间",
    "上课时间",
    "開始時間",
    "start time",
    "starttime",
    "hora inicio",
];
const TIME_END_KEYS: &[&str] = &[
    "结束时间",
    "下课时间",
    "結束時間",
    "end time",
    "endtime",
    "hora fin",
];

fn own_time_marker(cell_value: &str) -> bool {
    cell_value == "是"
        || cell_value.eq_ignore_ascii_case("true")
        || cell_value.eq_ignore_ascii_case("yes")
        || cell_value == "1"
}

fn parse_csv(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    let rows = parse_csv_rows(text);
    if rows.len() < 2 {
        return Err(ParseError::Internal("CSV 至少需要表头 + 1 行数据".into()));
    }
    let header: Vec<String> = rows[0]
        .iter()
        .map(|h| kotlin_trim(h).to_lowercase())
        .collect();

    let name_idx = find_col(&header, &["课程名", "课程", "名称", "course", "name"])
        .ok_or_else(|| ParseError::Internal("找不到课程名列".into()))?;
    let teacher_idx = find_col(&header, &["教师", "老师", "teacher"]);
    let room_idx = find_col(&header, &["教室", "位置", "地点", "room", "position"]);
    let time_start_idx = find_col(&header, TIME_START_KEYS);
    let time_end_idx = find_col(&header, TIME_END_KEYS);
    let own_time_idx = find_col(&header, OWN_TIME_KEYS);
    let day_idx = find_col(&header, &["星期", "周几", "day"])
        .ok_or_else(|| ParseError::Internal("找不到星期列".into()))?;
    let node_start_idx = find_col(
        &header,
        &["开始节数", "开始节次", "起节", "节次起", "start node"],
    );
    let node_end_idx = find_col(
        &header,
        &["结束节数", "结束节次", "止节", "节次止", "end node"],
    );
    let node_idx = if node_start_idx.is_none() && node_end_idx.is_none() {
        find_col(
            &header,
            &["节次", "节点", "上课节次", "node", "节", "class"],
        )
    } else {
        None
    };
    let week_idx = find_col(&header, &["周次", "周数", "weeks", "week"])
        .ok_or_else(|| ParseError::Internal("找不到周次列".into()))?;
    let type_idx = find_col(&header, &["类型", "type", "周类型"]);
    let note_idx = find_col(&header, &["备注", "note", "remark"]);
    if node_start_idx.is_none() && node_end_idx.is_none() && node_idx.is_none() {
        return Err(ParseError::Internal(
            "找不到节次列（需要 '节次' 或 '开始节数'+'结束节数'）".into(),
        ));
    }

    let mut courses: Vec<Course> = Vec::new();
    let mut node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();
    for row in rows.iter().skip(1) {
        if row.is_empty() || row.iter().all(|c| kotlin_is_blank(c)) {
            continue;
        }
        let name = cell(row, Some(name_idx));
        if kotlin_is_blank(&name) {
            continue;
        }
        let Some(day) = parse_day_col(&cell(row, Some(day_idx))) else {
            continue;
        };
        let (node_start, node_end) = if node_start_idx.is_some() && node_end_idx.is_some() {
            let Some(s) = kotlin_to_int(&cell(row, node_start_idx)) else {
                continue;
            };
            let Some(e) = kotlin_to_int(&cell(row, node_end_idx)) else {
                continue;
            };
            (s, e)
        } else {
            let Some(r) = parse_range(&cell(row, node_idx)) else {
                continue;
            };
            r
        };
        let step = (node_end - node_start + 1).max(1);

        let own_time_row = own_time_idx.is_some() && own_time_marker(&cell(row, own_time_idx));
        if !own_time_row && time_start_idx.is_some() && time_end_idx.is_some() {
            let range = format!("{}-{}", cell(row, time_start_idx), cell(row, time_end_idx));
            if let Some((st, et)) = parse_time_range(&range) {
                let prev = node_times.get(&node_start).copied();
                node_times.insert(
                    node_start,
                    (
                        prev.map(|p| p.0).unwrap_or(st),
                        if node_end == node_start {
                            et
                        } else {
                            prev.map(|p| p.1).unwrap_or(et)
                        },
                    ),
                );
                if node_end != node_start {
                    let prev_end = node_times.get(&node_end).copied();
                    node_times.insert(node_end, (prev_end.map(|p| p.0).unwrap_or(st), et));
                }
            }
        }

        let week_ranges = parse_week_ranges(&cell(row, Some(week_idx)));
        if week_ranges.is_empty() {
            continue;
        }
        let own_pair = if own_time_row {
            parse_time_range(&format!(
                "{}-{}",
                cell(row, time_start_idx),
                cell(row, time_end_idx)
            ))
        } else {
            None
        };
        for (start_week, end_week) in week_ranges {
            courses.push(Course {
                id: 0,
                group_id: String::new(),
                table_id: default_table_id,
                course_name: name.clone(),
                teacher: cell(row, teacher_idx),
                room: cell(row, room_idx),
                note: cell(row, note_idx),
                day,
                start_node: node_start,
                step,
                start_week,
                end_week,
                week_type: parse_type(&cell(row, type_idx)),
                color: default_color.to_string(),
                own_time: own_pair.is_some(),
                start_time: own_pair.map(|p| fmt_own_time(p.0)).unwrap_or_default(),
                end_time: own_pair.map(|p| fmt_own_time(p.1)).unwrap_or_default(),
                ..Course::default()
            });
        }
    }

    if courses.is_empty() {
        return Err(ParseError::Internal("未能解析任何课程".into()));
    }
    let nodes_per_day = node_times.keys().next_back().copied().unwrap_or(0);
    let mut result = lossless(
        "导入的 CSV 课表",
        &today_app(),
        courses,
        &build_time_json(&node_times),
        nodes_per_day,
        None,
    );
    result.undeclared = undeclared_fields(None, None);
    Ok(result)
}

// ---- HTML(ScheduleParser.kt:1286-1443) ----

fn parse_html(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    let tables = extract_html_tables(text);
    if tables.is_empty() {
        return Err(ParseError::Internal("HTML 中未找到表格".into()));
    }
    let mut courses: Vec<Course> = Vec::new();
    for rows in tables {
        if rows.is_empty() {
            continue;
        }
        courses.extend(parse_html_table_rows(
            &rows,
            default_table_id,
            default_color,
        )?);
    }
    if courses.is_empty() {
        return Err(ParseError::Internal("HTML 中未能解析出任何课程".into()));
    }
    let mut result = lossless("导入的 HTML 课表", &today_app(), courses, "", 0, None);
    result.undeclared = undeclared_fields(None, None);
    Ok(result)
}

/// 非 DOM 正则抽取(:1304-1331): tag 剥除 + 实体解码 + trim。
fn extract_html_tables(html: &str) -> Vec<Vec<Vec<String>>> {
    static TABLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?is)<table[^>]*>(.*?)</table>").unwrap());
    static TR: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?is)<tr[^>]*>(.*?)</tr>").unwrap());
    static CELL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?is)<(td|th)[^>]*>(.*?)</\\1>").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?is)<[^>]+>").unwrap());

    let mut tables = Vec::new();
    for t in TABLE.captures_iter(html).flatten() {
        let body = t.get(1).map(|g| g.as_str()).unwrap_or("");
        let mut rows = Vec::new();
        for tr in TR.captures_iter(body).flatten() {
            let tr_body = tr.get(1).map(|g| g.as_str()).unwrap_or("");
            let cells: Vec<String> = CELL
                .captures_iter(tr_body)
                .flatten()
                .map(|c| {
                    let inner = c.get(2).map(|g| g.as_str()).unwrap_or("");
                    let text = TAG.replace_all(inner, "");
                    kotlin_trim(
                        &text
                            .replace("&nbsp;", " ")
                            .replace("&amp;", "&")
                            .replace("&lt;", "<")
                            .replace("&gt;", ">")
                            .replace("&quot;", "\""),
                    )
                    .to_string()
                })
                .collect();
            if !cells.is_empty() {
                rows.push(cells);
            }
        }
        if !rows.is_empty() {
            tables.push(rows);
        }
    }
    tables
}

fn parse_html_table_rows(
    rows: &[Vec<String>],
    default_table_id: i64,
    default_color: &str,
) -> Result<Vec<Course>, ParseError> {
    let header_idx = rows.iter().position(|row| {
        let t = row.join(" ").to_lowercase();
        t.contains("课程") || t.contains("course") || t.contains("name")
    });
    let Some(header_idx) = header_idx else {
        let text = rows
            .iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        return Ok(parse_simple_text(&text, default_table_id, default_color)
            .map(|r| r.courses)
            .unwrap_or_default());
    };
    let header: Vec<String> = rows[header_idx]
        .iter()
        .map(|h| kotlin_trim(h).to_lowercase())
        .collect();
    let Some(name_idx) = find_col(&header, &["课程", "course", "name"]) else {
        return Ok(Vec::new());
    };
    let teacher_idx = find_col(&header, &["教师", "老师", "teacher"]);
    let room_idx = find_col(&header, &["教室", "位置", "room", "position", "地点"]);
    let day_idx = find_col(&header, &["星期", "周几", "day"]);
    let node_start_idx = find_col(
        &header,
        &["开始节数", "开始节次", "起节", "节次起", "start node"],
    );
    let node_end_idx = find_col(
        &header,
        &["结束节数", "结束节次", "止节", "节次止", "end node"],
    );
    let node_idx = if node_start_idx.is_none() && node_end_idx.is_none() {
        find_col(&header, &["节次", "节点", "node", "上课节次"])
    } else {
        None
    };
    let week_idx = find_col(&header, &["周次", "周数", "weeks", "week"]);
    let type_idx = find_col(&header, &["类型", "type"]);
    let note_idx = find_col(&header, &["备注", "note"]);
    let own_time_idx = find_col(&header, OWN_TIME_KEYS);
    let time_start_idx = find_col(&header, TIME_START_KEYS);
    let time_end_idx = find_col(&header, TIME_END_KEYS);
    if node_start_idx.is_none() && node_end_idx.is_none() && node_idx.is_none() {
        return Ok(Vec::new());
    }
    if week_idx.is_none() {
        return Ok(Vec::new());
    }

    let mut courses = Vec::new();
    for row in rows.iter().skip(header_idx + 1) {
        if row.is_empty() || row.iter().all(|c| kotlin_is_blank(c)) {
            continue;
        }
        let name = cell(row, Some(name_idx));
        if kotlin_is_blank(&name) {
            continue;
        }
        let Some(day) = parse_day_col(&cell(row, day_idx)) else {
            continue;
        };
        let (node_start, node_end) = if node_start_idx.is_some() && node_end_idx.is_some() {
            let Some(s) = kotlin_to_int(&cell(row, node_start_idx)) else {
                continue;
            };
            let Some(e) = kotlin_to_int(&cell(row, node_end_idx)) else {
                continue;
            };
            (s, e)
        } else {
            let Some(r) = parse_range(&cell(row, node_idx)) else {
                continue;
            };
            r
        };
        let step = (node_end - node_start + 1).max(1);
        let week_ranges = parse_week_ranges(&cell(row, week_idx));
        if week_ranges.is_empty() {
            continue;
        }
        let own_pair = if own_time_idx.is_some() && own_time_marker(&cell(row, own_time_idx)) {
            parse_time_range(&format!(
                "{}-{}",
                cell(row, time_start_idx),
                cell(row, time_end_idx)
            ))
        } else {
            None
        };
        for (start_week, end_week) in week_ranges {
            courses.push(Course {
                id: 0,
                group_id: String::new(),
                table_id: default_table_id,
                course_name: name.clone(),
                teacher: cell(row, teacher_idx),
                room: cell(row, room_idx),
                note: cell(row, note_idx),
                day,
                start_node: node_start,
                step,
                start_week,
                end_week,
                week_type: parse_type(&cell(row, type_idx)),
                color: default_color.to_string(),
                own_time: own_pair.is_some(),
                start_time: own_pair.map(|p| fmt_own_time(p.0)).unwrap_or_default(),
                end_time: own_pair.map(|p| fmt_own_time(p.1)).unwrap_or_default(),
                ..Course::default()
            });
        }
    }
    Ok(courses)
}
