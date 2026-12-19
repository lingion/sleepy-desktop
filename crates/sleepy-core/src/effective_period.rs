//! EffectivePeriodResolver.kt(228 行, b356e2349)直译 — 夏令/冬令组合作息
//! fail-closed 校验与按日解析。非法输入一律 Err 带可诊断文案(逐字对齐
//! IllegalArgumentException message), 禁静默用 base 兜底。
//!
//! JSON 语法层对位 kotlinx.serialization 严格解析(拒尾随/尾逗号/单引号/裸键),
//! 重复键扫描独立于解析器(不依赖 org.json 平台差异); 行规范化走真实共享
//! parse_time_slot_rows(字段已完整严格, 不会触发 12 行 smart 默认兜底)。

use std::collections::HashSet;

use chrono::NaiveDate;
use serde_json::{json, Value};

use crate::time_table::{build_time_json_from_rows, parse_time_slot_rows, TimeSlotRow};

const MAX_PERIODS: i64 = 366;
const MAX_SOURCE_INTEGER: i64 = 9_007_199_254_740_991;

/// Rule(:50-60): 显式分钟时长是元数据, 绝不用于重建时钟。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub default_class_duration: i64,
    pub default_break_duration: i64,
    pub time_slots: Vec<TimeSlotRow>,
    pub time_json: String,
}

/// ValidatedSchedule(:36-47): 校验后不可变快照(Rust 所有权对位
/// Collections.unmodifiableList)。源顺序即优先级; 闭区间; 间隙回 base。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSchedule {
    pub name: Option<String>,
    pub base_time_json: String,
    pub public_schedules: Vec<Rule>,
}

impl ValidatedSchedule {
    /// resolve(:44-46): 首命中闭区间, 无命中回 base。
    pub fn resolve(&self, date: NaiveDate) -> String {
        self.public_schedules
            .iter()
            .find(|r| r.start_date <= date && date <= r.end_date)
            .map(|r| r.time_json.clone())
            .unwrap_or_else(|| self.base_time_json.clone())
    }
}

/// validate(:63-108): 校验 base 与每条规则(含查询日不会命中的规则)。
pub fn validate(base_json: &str, combo_json: &str) -> Result<ValidatedSchedule, String> {
    let base_value = parse_json(base_json, "base")?;
    let base_array = base_value
        .as_array()
        .ok_or_else(|| "base must be an array".to_string())?;
    if base_array.is_empty() || base_array.len() as i64 > MAX_PERIODS {
        return Err(format!("base must contain 1..{MAX_PERIODS} periods"));
    }
    let first = base_array[0]
        .as_object()
        .ok_or_else(|| "base[0] must be an object".to_string())?;
    let source_base = first.contains_key("number");
    let base = parse_rows(base_array, source_base, "base")?;
    for (index, row) in base.iter().enumerate() {
        if row.node != index as i32 + 1 {
            return Err("base period numbers must be ordered and consecutive from 1".to_string());
        }
    }
    validate_complete_rows(&base, "base")?;
    let base_time_json = build_time_json_from_rows(&base);
    let combo_value = parse_json(combo_json, "combination")?;
    let combo = combo_value
        .as_object()
        .ok_or_else(|| "combination must be an object".to_string())?;
    let name = if combo.contains_key("name") {
        Some(string_field(combo, "name", "combination")?)
    } else {
        None
    };
    let rules_array = combo
        .get("publicSchedules")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "combination.publicSchedules must be an array".to_string())?;
    let mut rules = Vec::with_capacity(rules_array.len());
    for (index, element) in rules_array.iter().enumerate() {
        let path = format!("publicSchedules[{index}]");
        let rule = element
            .as_object()
            .ok_or_else(|| format!("{path} must be an object"))?;
        let rule_name = string_field(rule, "name", &path)?;
        let start = parse_date(
            &string_field(rule, "startDate", &path)?,
            &format!("{path}.startDate"),
        )?;
        let end = parse_date(
            &string_field(rule, "endDate", &path)?,
            &format!("{path}.endDate"),
        )?;
        if end < start {
            return Err(format!("{path}.endDate must not precede startDate"));
        }
        let class_duration = duration(rule, "defaultClassDuration", 45, 1, &path)?;
        let break_duration = duration(rule, "defaultBreakDuration", 10, 0, &path)?;
        let differences_array = rule
            .get("timeSlots")
            .and_then(|v| v.as_array())
            .ok_or_else(|| format!("{path}.timeSlots must be an array"))?;
        if differences_array.len() > base.len() {
            return Err(format!("{path} contains too many difference periods"));
        }
        let differences = parse_rows(differences_array, true, &format!("{path}.timeSlots"))?;
        let distinct: HashSet<i32> = differences.iter().map(|r| r.node).collect();
        if distinct.len() != differences.len() {
            return Err(format!(
                "{path} contains duplicate difference period numbers"
            ));
        }
        if differences
            .iter()
            .any(|r| r.node < 1 || r.node > base.len() as i32)
        {
            return Err(format!(
                "{path} difference period numbers must exist in the base"
            ));
        }
        let merged: Vec<TimeSlotRow> = base
            .iter()
            .map(
                |row| match differences.iter().find(|d| d.node == row.node) {
                    Some(d) => TimeSlotRow {
                        node: row.node,
                        start: d.start.clone(),
                        end: d.end.clone(),
                        edge_class: row.edge_class,
                    },
                    None => row.clone(),
                },
            )
            .collect();
        validate_complete_rows(&merged, &path)?;
        rules.push(Rule {
            name: rule_name,
            start_date: start,
            end_date: end,
            default_class_duration: class_duration,
            default_break_duration: break_duration,
            time_slots: differences,
            time_json: build_time_json_from_rows(&merged),
        });
    }
    Ok(ValidatedSchedule {
        name,
        base_time_json,
        public_schedules: rules,
    })
}

/// resolve(base, combo, date)(:110-111)。
pub fn resolve(base_json: &str, combo_json: &str, date: NaiveDate) -> Result<String, String> {
    Ok(validate(base_json, combo_json)?.resolve(date))
}

/// resolve(base, combo, dateString)(:113-114)。
pub fn resolve_date_str(base_json: &str, combo_json: &str, date: &str) -> Result<String, String> {
    let parsed = parse_date(date, "date")?;
    resolve(base_json, combo_json, parsed)
}

/// ImportedPeriodTableDraft.usableComboScheduleJson(:9-13): 组合仅当对确认
/// base 行可用才保留, 否则 ""。不可用季节规则不阻断导入: 课程仍按 base 作息。
pub fn usable_combo_schedule_json(confirmed_time_json: &str, combo_schedule_json: &str) -> String {
    if crate::format::kotlin_is_blank(combo_schedule_json) {
        return String::new();
    }
    if validate(confirmed_time_json, combo_schedule_json).is_ok() {
        combo_schedule_json.to_string()
    } else {
        String::new()
    }
}

/// ImportedPeriodTableDraft.importedPeriodTableDraft(:16-28): 绑定既有共享
/// 作息表 → 不建表(None); 组合非空白 + 绑定 → Err(require 文案逐字)。
/// 否则确认行自建新表, nodes = 行数下限 1。
pub fn imported_period_table_draft(
    binding_id: Option<i64>,
    name: &str,
    confirmed_time_json: &str,
    combo_schedule_json: &str,
) -> Result<Option<crate::model::PeriodTable>, String> {
    if binding_id.is_some() {
        if !crate::format::kotlin_is_blank(combo_schedule_json) {
            return Err("组合时段不能绑定已有共享作息表，请选择新建作息表".to_string());
        }
        return Ok(None);
    }
    let nodes = parse_time_slot_rows(confirmed_time_json).len().max(1) as i32;
    Ok(Some(crate::model::PeriodTable {
        name: name.to_string(),
        nodes_per_day: nodes,
        time_json: confirmed_time_json.to_string(),
        combo_schedule_json: usable_combo_schedule_json(confirmed_time_json, combo_schedule_json),
        ..Default::default()
    }))
}

/// parseJson(:116-122): 先严格语法, 再独立重复键扫描。
fn parse_json(raw: &str, path: &str) -> Result<Value, String> {
    let value: Value =
        serde_json::from_str(raw).map_err(|_| format!("{path} must be valid JSON"))?;
    reject_duplicate_keys(raw, path)?;
    Ok(value)
}

/// rejectDuplicateKeys(:124-147): 原串扫描, 对象键去重按解码后内容
/// ("num\\u0062er" 与 "number" 撞键也拒); 空白跳过用 Kotlin Char.isWhitespace。
fn reject_duplicate_keys(raw: &str, path: &str) -> Result<(), String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut objects: Vec<HashSet<String>> = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        match chars[index] {
            '{' => objects.push(HashSet::new()),
            '}' => {
                objects.pop();
            }
            '"' => {
                let start = index;
                index += 1;
                // 输入已过严格 JSON 校验, 字符串必闭合, 下标安全。
                while chars[index] != '"' {
                    if chars[index] == '\\' {
                        index += 1;
                    }
                    index += 1;
                }
                let mut next = index + 1;
                while next < chars.len() && crate::format::kotlin_char_is_whitespace(chars[next]) {
                    next += 1;
                }
                if next < chars.len() && chars[next] == ':' {
                    let literal: String = chars[start..=index].iter().collect();
                    let key: String = serde_json::from_str(&literal)
                        .map_err(|_| format!("{path} must be valid JSON"))?;
                    let set = objects
                        .last_mut()
                        .ok_or_else(|| format!("{path} must be valid JSON"))?;
                    if !set.insert(key.clone()) {
                        return Err(format!("{path} contains duplicate field {key}"));
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    Ok(())
}

/// parseRows(:149-176): dialect 互斥 + 严格字段校验, 规范化后走真实共享解析器。
fn parse_rows(array: &[Value], source: bool, path: &str) -> Result<Vec<TimeSlotRow>, String> {
    let native_keys = ["node", "start", "end"];
    let source_keys = ["number", "startTime", "endTime"];
    let mut canonical: Vec<Value> = Vec::with_capacity(array.len());
    for (index, element) in array.iter().enumerate() {
        let row_path = format!("{path}[{index}]");
        let row = element
            .as_object()
            .ok_or_else(|| format!("{row_path} must be an object"))?;
        let forbidden: &[&str] = if source { &native_keys } else { &source_keys };
        if forbidden.iter().any(|k| row.contains_key(*k)) {
            return Err(format!("{row_path} mixes source and native period fields"));
        }
        let (node_key, start_key, end_key) = if source {
            ("number", "startTime", "endTime")
        } else {
            ("node", "start", "end")
        };
        let node = integer(row.get(node_key), &format!("{row_path}.{node_key}"))?;
        if !(1..=MAX_PERIODS).contains(&node) {
            return Err(format!("{row_path}.{node_key} must be in 1..{MAX_PERIODS}"));
        }
        let start = string_field(row, start_key, &row_path)?;
        let end = string_field(row, end_key, &row_path)?;
        validate_clock_pair(&start, &end, &row_path)?;
        let mut converted = json!({"node": node, "start": start, "end": end});
        if !source && row.contains_key("edge") {
            let edge = string_field(row, "edge", &row_path)?;
            if edge != "before" && edge != "after" {
                return Err(format!("{row_path}.edge must be before or after"));
            }
            converted["edge"] = json!(edge);
        }
        canonical.push(converted);
    }
    // 字段与类型已完整严格, 共享解析器不会静默替换成默认十二行。
    Ok(parse_time_slot_rows(&Value::Array(canonical).to_string()))
}

/// validateCompleteRows(:178-188): 首尾相邻判(start >= previousEnd)。
fn validate_complete_rows(rows: &[TimeSlotRow], path: &str) -> Result<(), String> {
    let mut previous_end: Option<&str> = None;
    for row in rows {
        let row_path = format!("{path} period {}", row.node);
        validate_clock_pair(&row.start, &row.end, &row_path)?;
        if let Some(prev) = previous_end {
            if row.start.as_str() < prev {
                return Err(format!(
                    "{row_path} overlaps or precedes the previous period"
                ));
            }
        }
        previous_end = Some(&row.end);
    }
    Ok(())
}

/// validateClockPair(:190-193): 严格 HH:mm + end 晚于 start(定宽字典序即时刻序)。
fn validate_clock_pair(start: &str, end: &str, path: &str) -> Result<(), String> {
    if !clock_matches(start) || !clock_matches(end) {
        return Err(format!("{path} clocks must be strict HH:mm"));
    }
    if end <= start {
        return Err(format!("{path} end must be later than start"));
    }
    Ok(())
}

/// clock Regex("(?:[01][0-9]|2[0-3]):[0-5][0-9]") matchEntire。
fn clock_matches(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && ((b[0] == b'0' || b[0] == b'1') && b[1].is_ascii_digit()
            || (b[0] == b'2' && (b'0'..=b'3').contains(&b[1])))
        && b[2] == b':'
        && (b'0'..=b'5').contains(&b[3])
        && b[4].is_ascii_digit()
}

/// parseDate(:195-204): 严格 YYYY-MM-DD + 真实历日 + 年正。
fn parse_date(raw: &str, path: &str) -> Result<NaiveDate, String> {
    let b = raw.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && [0, 1, 2, 3, 5, 6, 8, 9]
            .iter()
            .all(|&i| b[i].is_ascii_digit());
    if !shape_ok {
        return Err(format!("{path} must be strict YYYY-MM-DD"));
    }
    let year: i32 = raw[0..4]
        .parse()
        .map_err(|_| format!("{path} must be an existing calendar date"))?;
    let month: u32 = raw[5..7]
        .parse()
        .map_err(|_| format!("{path} must be an existing calendar date"))?;
    let day: u32 = raw[8..10]
        .parse()
        .map_err(|_| format!("{path} must be an existing calendar date"))?;
    let parsed = NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| format!("{path} must be an existing calendar date"))?;
    if year < 1 {
        return Err(format!("{path} year must be positive"));
    }
    Ok(parsed)
}

/// string(:206-210): 必须是 JSON 字符串原语。
fn string_field(
    object: &serde_json::Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<String, String> {
    match object.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(format!("{path}.{key} must be a string")),
    }
}

/// integerLiteral Regex("-?(?:0|[1-9][0-9]*)") matchEntire。
fn integer_literal_matches(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    digits == "0" || !digits.starts_with('0')
}

/// integer(:212-218): 非字符串原语 + 整数字面量 + i64 可表示。
fn integer(element: Option<&Value>, path: &str) -> Result<i64, String> {
    let err = || format!("{path} must be an integer");
    let Some(Value::Number(n)) = element else {
        return Err(err());
    };
    if !integer_literal_matches(&n.to_string()) {
        return Err(err());
    }
    n.as_i64().ok_or_else(err)
}

/// duration(:220-225): 缺省元数据默认; 显式值必须在 minimum..MAX_SOURCE_INTEGER。
fn duration(
    rule: &serde_json::Map<String, Value>,
    key: &str,
    default: i64,
    minimum: i64,
    path: &str,
) -> Result<i64, String> {
    if !rule.contains_key(key) {
        return Ok(default);
    }
    let value = integer(rule.get(key), &format!("{path}.{key}"))?;
    if !(minimum..=MAX_SOURCE_INTEGER).contains(&value) {
        return Err(format!(
            "{path}.{key} must be in {minimum}..{MAX_SOURCE_INTEGER}"
        ));
    }
    Ok(value)
}
