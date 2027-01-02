//! EffectivePeriodResolver.kt(组合夏令冬令作息校验/解析) +
//! ImportedPeriodTableDraft.kt(usableComboScheduleJson/importedPeriodTableDraft)
//! + DateUtils.normalizeStartDate 的导入侧对位。

use std::sync::LazyLock;

use chrono::{Datelike, NaiveDate, NaiveTime};
use fancy_regex::Regex;
use serde_json::Value;

use sleepy_core::model::PeriodTable;
use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows, TimeSlotRow};

const MAX_PERIODS: usize = 366;
const MAX_SOURCE_INTEGER: i64 = 9_007_199_254_740_991;

fn clock_re() -> &'static Regex {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z").expect("clock"));
    &RE
}

fn date_re() -> &'static Regex {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\A[0-9]{4}-[0-9]{2}-[0-9]{2}\z").expect("date"));
    &RE
}

/// kotlinx Json.parseToJsonElement 严格性: 拒绝尾随与重复键。
/// serde_json::from_str 全消费; 重复键单独扫描(与 Android/JVM org.json 无关)。
fn parse_json_strict(raw: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(raw).ok()?;
    reject_duplicate_keys(raw).then_some(value)
}

/// EffectivePeriodResolver.rejectDuplicateKeys(:166-191) 等价扫描。
fn reject_duplicate_keys(raw: &str) -> bool {
    let chars: Vec<char> = raw.chars().collect();
    let mut stack: Vec<std::collections::HashSet<String>> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' => stack.push(std::collections::HashSet::new()),
            '}' => {
                stack.pop();
            }
            '"' => {
                let start = i;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if i >= chars.len() {
                    return false;
                }
                let literal: String = chars[start..=i].iter().collect();
                let mut next = i + 1;
                while next < chars.len() && chars[next].is_whitespace() {
                    next += 1;
                }
                if next < chars.len() && chars[next] == ':' {
                    let Ok(Value::String(key)) = serde_json::from_str::<Value>(&literal) else {
                        return false;
                    };
                    match stack.last_mut() {
                        Some(set) => {
                            if !set.insert(key) {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    true
}

fn validate_clock_pair(start: &str, end: &str) -> Option<(NaiveTime, NaiveTime)> {
    if !clock_re().is_match(start).unwrap_or(false) || !clock_re().is_match(end).unwrap_or(false) {
        return None;
    }
    let s = NaiveTime::parse_from_str(start, "%H:%M").ok()?;
    let e = NaiveTime::parse_from_str(end, "%H:%M").ok()?;
    (e > s).then_some((s, e))
}

fn parse_date_strict(raw: &str) -> Option<NaiveDate> {
    if !date_re().is_match(raw).unwrap_or(false) {
        return None;
    }
    let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
    (date.year() >= 1).then_some(date)
}

fn string_field<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key)?.as_str()
}

/// kotlinx JsonPrimitive.content 整数字面量判定: 非字符串且匹配 integerLiteral。
fn integer_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<i64> {
    match obj.get(key)? {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                return Some(i);
            }
            // 浮点形态不匹配整数字面量(kotlinx content = "2.0" 不匹配)。
            None
        }
        _ => None,
    }
}

fn validate_complete_rows(rows: &[TimeSlotRow]) -> Option<()> {
    let mut previous_end: Option<NaiveTime> = None;
    for row in rows {
        let (start, end) = validate_clock_pair(&row.start, &row.end)?;
        if let Some(pe) = previous_end {
            if start < pe {
                return None;
            }
        }
        previous_end = Some(end);
    }
    Some(())
}

fn parse_rows(array: &[Value], source: bool) -> Option<Vec<TimeSlotRow>> {
    let native_keys = ["node", "start", "end"];
    let source_keys = ["number", "startTime", "endTime"];
    let mut canonical = Vec::with_capacity(array.len());
    for element in array {
        let row = element.as_object()?;
        let forbidden: &[&str] = if source { &native_keys } else { &source_keys };
        if forbidden.iter().any(|k| row.contains_key(*k)) {
            return None;
        }
        let (node_key, start_key, end_key) = if source {
            ("number", "startTime", "endTime")
        } else {
            ("node", "start", "end")
        };
        let node = integer_field(row, node_key)?;
        if node < 1 || node > MAX_PERIODS as i64 {
            return None;
        }
        let start = string_field(row, start_key)?;
        let end = string_field(row, end_key)?;
        validate_clock_pair(start, end)?;
        let mut obj = serde_json::Map::new();
        obj.insert("node".into(), Value::Number((node as i32).into()));
        obj.insert("start".into(), Value::String(start.to_string()));
        obj.insert("end".into(), Value::String(end.to_string()));
        if !source {
            if let Some(edge) = row.get("edge") {
                let edge = edge.as_str()?;
                if edge != "before" && edge != "after" {
                    return None;
                }
                obj.insert("edge".into(), Value::String(edge.to_string()));
            }
        }
        canonical.push(Value::Object(obj));
    }
    Some(parse_time_slot_rows(&Value::Array(canonical).to_string()))
}

/// EffectivePeriodResolver.Rule。
#[derive(Debug, Clone, PartialEq)]
pub struct ComboRule {
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub default_class_duration: i64,
    pub default_break_duration: i64,
    pub time_slots: Vec<TimeSlotRow>,
    pub time_json: String,
}

/// EffectivePeriodResolver.ValidatedSchedule。
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedSchedule {
    pub name: Option<String>,
    pub base_time_json: String,
    pub public_schedules: Vec<ComboRule>,
}

impl ValidatedSchedule {
    /// resolve(date): 源序优先, 闭区间首命中, 间隙用 base。
    pub fn resolve(&self, date: NaiveDate) -> String {
        self.public_schedules
            .iter()
            .find(|r| date >= r.start_date && date <= r.end_date)
            .map(|r| r.time_json.clone())
            .unwrap_or_else(|| self.base_time_json.clone())
    }
}

/// EffectivePeriodResolver.validate(:98-146): 全量校验 base 与每条规则。
/// 任一 require 失败 → None(对位 IllegalArgumentException)。
pub fn validate_combo(base_json: &str, combo_json: &str) -> Option<ValidatedSchedule> {
    let base_value = parse_json_strict(base_json)?;
    let base_array = base_value.as_array()?;
    if base_array.is_empty() || base_array.len() > MAX_PERIODS {
        return None;
    }
    let first = base_array.first()?.as_object()?;
    let source_base = first.contains_key("number");
    let base = parse_rows(base_array, source_base)?;
    for (index, row) in base.iter().enumerate() {
        if row.node != (index + 1) as i32 {
            return None;
        }
    }
    validate_complete_rows(&base)?;
    let base_time_json = build_time_json_from_rows(&base);

    let combo = parse_json_strict(combo_json)?;
    let combo = combo.as_object()?;
    let name = if combo.contains_key("name") {
        Some(string_field(combo, "name")?.to_string())
    } else {
        None
    };
    let rules_array = combo.get("publicSchedules")?.as_array()?;
    let mut rules = Vec::with_capacity(rules_array.len());
    for element in rules_array {
        let rule = element.as_object()?;
        let rule_name = string_field(rule, "name")?.to_string();
        let start = parse_date_strict(string_field(rule, "startDate")?)?;
        let end = parse_date_strict(string_field(rule, "endDate")?)?;
        if end < start {
            return None;
        }
        let class_duration = duration(rule, "defaultClassDuration", 45, 1)?;
        let break_duration = duration(rule, "defaultBreakDuration", 10, 0)?;
        let differences_array = rule.get("timeSlots")?.as_array()?;
        if differences_array.len() > base.len() {
            return None;
        }
        let differences = parse_rows(differences_array, true)?;
        let mut seen = std::collections::HashSet::new();
        if !differences.iter().all(|r| seen.insert(r.node)) {
            return None;
        }
        if !differences
            .iter()
            .all(|r| r.node >= 1 && (r.node as usize) <= base.len())
        {
            return None;
        }
        let by_number: std::collections::HashMap<i32, &TimeSlotRow> =
            differences.iter().map(|r| (r.node, r)).collect();
        let merged: Vec<TimeSlotRow> = base
            .iter()
            .map(|row| match by_number.get(&row.node) {
                Some(diff) => TimeSlotRow {
                    node: row.node,
                    start: diff.start.clone(),
                    end: diff.end.clone(),
                    edge_class: row.edge_class,
                },
                None => row.clone(),
            })
            .collect();
        validate_complete_rows(&merged)?;
        rules.push(ComboRule {
            name: rule_name,
            start_date: start,
            end_date: end,
            default_class_duration: class_duration,
            default_break_duration: break_duration,
            time_slots: differences,
            time_json: build_time_json_from_rows(&merged),
        });
    }
    Some(ValidatedSchedule {
        name,
        base_time_json,
        public_schedules: rules,
    })
}

fn duration(
    rule: &serde_json::Map<String, Value>,
    key: &str,
    default: i64,
    minimum: i64,
) -> Option<i64> {
    if !rule.contains_key(key) {
        return Some(default);
    }
    let value = integer_field(rule, key)?;
    (value >= minimum && value <= MAX_SOURCE_INTEGER).then_some(value)
}

/// EffectivePeriodResolver.resolve(base, combo, date)。
pub fn resolve_combo(base_json: &str, combo_json: &str, date: NaiveDate) -> Option<String> {
    Some(validate_combo(base_json, combo_json)?.resolve(date))
}

/// ImportedPeriodTableDraft.usableComboScheduleJson(:8-12): 不可用组合清空,
/// 课程仍按 base 作息导入。
pub fn usable_combo_schedule_json(confirmed_time_json: &str, combo_schedule_json: &str) -> String {
    if sleepy_core::format::kotlin_is_blank(combo_schedule_json) {
        return String::new();
    }
    if validate_combo(confirmed_time_json, combo_schedule_json).is_some() {
        combo_schedule_json.to_string()
    } else {
        String::new()
    }
}

/// ImportedPeriodTableDraft.importedPeriodTableDraft(:15-28)。
/// 绑定已有共享作息表时返回 None(不建表); 组合非空+绑定 → Err(对位 require)。
pub fn imported_period_table_draft(
    binding_id: Option<i64>,
    name: &str,
    confirmed_time_json: &str,
    combo_schedule_json: &str,
) -> Result<Option<PeriodTable>, String> {
    if binding_id.is_some() {
        if !sleepy_core::format::kotlin_is_blank(combo_schedule_json) {
            return Err("组合时段不能绑定已有共享作息表，请选择新建作息表".to_string());
        }
        return Ok(None);
    }
    let nodes = parse_time_slot_rows(confirmed_time_json).len().max(1) as i32;
    Ok(Some(PeriodTable {
        name: name.to_string(),
        nodes_per_day: nodes,
        time_json: confirmed_time_json.to_string(),
        combo_schedule_json: usable_combo_schedule_json(confirmed_time_json, combo_schedule_json),
        ..PeriodTable::default()
    }))
}

/// DateUtils.normalizeStartDate(:62-66): 归一到所在周周一, 解析失败原样返回。
pub fn normalize_start_date(start_date: &str) -> String {
    match NaiveDate::parse_from_str(start_date, "%Y-%m-%d") {
        Ok(date) => crate::clock::monday_of(date).format("%Y-%m-%d").to_string(),
        Err(_) => start_date.to_string(),
    }
}
