//! 课表节点时间表的共享纯逻辑(core-1 最小切片)。
//! 证据: TimeTableUtils.kt(TimeTableUtils.kt:53-66 DEFAULT_TIME_JSON、
//! parseNodes、timeToNode)。core-5 将在此扩展水合/combo/remap 全量。

use chrono::NaiveTime;

use crate::format::kotlin_to_int;

/// timeJson 的唯一权威默认值(12 节 / 45-50 分钟)。
/// 与安卓 DEFAULT_TIME_JSON 逐字节一致: Kotlin 原始字符串不做缩进剥离,
/// 首行 "[" 后每行 12 空格, 末行 "]" 前 8 空格(TimeTableUtils.kt:53-66)。
pub const DEFAULT_TIME_JSON: &str = "[
            {\"node\":1,\"start\":\"08:00\",\"end\":\"08:45\"},
            {\"node\":2,\"start\":\"08:55\",\"end\":\"09:40\"},
            {\"node\":3,\"start\":\"10:00\",\"end\":\"10:45\"},
            {\"node\":4,\"start\":\"10:55\",\"end\":\"11:40\"},
            {\"node\":5,\"start\":\"14:00\",\"end\":\"14:45\"},
            {\"node\":6,\"start\":\"14:55\",\"end\":\"15:40\"},
            {\"node\":7,\"start\":\"16:00\",\"end\":\"16:45\"},
            {\"node\":8,\"start\":\"16:55\",\"end\":\"17:40\"},
            {\"node\":9,\"start\":\"19:00\",\"end\":\"19:45\"},
            {\"node\":10,\"start\":\"19:55\",\"end\":\"20:40\"},
            {\"node\":11,\"start\":\"20:50\",\"end\":\"21:35\"},
            {\"node\":12,\"start\":\"21:45\",\"end\":\"22:30\"}
        ]";

/// 单节时间(TimeTableUtils.NodeTime)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeTime {
    pub node: i32,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

/// 严格分钟钟面 "(?:[01]\d|2[0-3]):[0-5]\d", 先 trim(TimeTableUtils.parsePeriodClock)。
fn parse_period_clock(raw: &str) -> Option<NaiveTime> {
    let v = raw.trim();
    let b = v.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return None;
    }
    let hour_ok = (b[0] == b'0' || b[0] == b'1') && b[1].is_ascii_digit()
        || b[0] == b'2' && (b'0'..=b'3').contains(&b[1]);
    let min_ok = (b'0'..=b'5').contains(&b[3]) && b[4].is_ascii_digit();
    if !hour_ok || !min_ok {
        return None;
    }
    NaiveTime::parse_from_str(v, "%H:%M").ok()
}

/// 解析 timeJson → 按 node 升序去重列表; 兼容无 node 键旧格式按数组序号补(1 起)。
/// 任何解析失败/重复节点 → 空列表(TimeTableUtils.parseNodesUncached)。
pub fn parse_nodes(time_json: &str) -> Vec<NodeTime> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(time_json) else {
        return Vec::new();
    };
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    let mut nodes = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return Vec::new();
        };
        let node = if !obj.contains_key("node") {
            (i + 1) as i32
        } else {
            // opt("node")?.toString()?.toIntOrNull(): 数字/字符串都转字符串再严格解析;
            // null/bool/嵌套 → None → 整体失败。
            let raw = match &obj["node"] {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                _ => return Vec::new(),
            };
            match kotlin_to_int(&raw) {
                Some(n) => n,
                None => return Vec::new(),
            }
        };
        let (Some(start_raw), Some(end_raw)) = (
            obj.get("start").and_then(|v| v.as_str()),
            obj.get("end").and_then(|v| v.as_str()),
        ) else {
            return Vec::new();
        };
        let (Some(start), Some(end)) = (parse_period_clock(start_raw), parse_period_clock(end_raw))
        else {
            return Vec::new();
        };
        nodes.push(NodeTime { node, start, end });
    }
    nodes.sort_by_key(|n| n.node);
    let mut seen = std::collections::HashSet::new();
    if !nodes.iter().all(|n| seen.insert(n.node)) {
        return Vec::new();
    }
    nodes
}

/// 按课程起止时间反算等效 (startNode, step)(TimeTableUtils.timeToNode)。
/// - startNode = start <= 课程开始 的最大节点(向下取); 早于首节取第 1 节
/// - endNode = 从 startNode 起沿节点序连续延伸的最后一节(下一节 start < 课程结束),
///   绝不跨节次空隙吸附(2026-09-09 用户否决跨空隙撑大 step)
/// - step = endNode - startNode + 1; 解析失败/时间表空/退化 → None
pub fn time_to_node(start_time: &str, end_time: &str, time_json: &str) -> Option<(i32, i32)> {
    let nodes = parse_nodes(time_json);
    if nodes.is_empty() {
        return None;
    }
    let st = NaiveTime::parse_from_str(start_time, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(start_time, "%H:%M"))
        .ok()?;
    let et = NaiveTime::parse_from_str(end_time, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(end_time, "%H:%M"))
        .ok()?;

    let start_idx = nodes.iter().rposition(|n| n.start <= st).unwrap_or(0);
    let mut end_idx = start_idx;
    let mut i = start_idx + 1;
    while i < nodes.len() && nodes[i].start < et {
        end_idx = i;
        i += 1;
    }
    let start_node = nodes[start_idx].node;
    let end_node = nodes[end_idx].node;
    if end_node < start_node {
        return None;
    }
    Some((start_node, end_node - start_node + 1))
}

// ---- 编辑行层(TimeTableUtils.kt:362-370/441-473/511-577/683-753/1166-1182, core-4) ----

/// 边缘节次身份(TimeTableUtils.EdgeClass:912)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeClass {
    Before,
    After,
}

/// 编辑行(TimeSlotRow:362-370)。start/end 是原样字符串(可含错误, 交给校验器)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSlotRow {
    pub node: i32,
    pub start: String,
    pub end: String,
    pub edge_class: Option<EdgeClass>,
}

/// smartStartDefault(:1166-1173)。
pub fn smart_start_default(node: i32) -> &'static str {
    match node {
        n if n <= 2 => "08:00",
        n if n <= 4 => "10:00",
        n if n <= 6 => "14:00",
        n if n <= 8 => "16:00",
        n if n <= 10 => "19:00",
        _ => "20:50",
    }
}

/// smartEndDefault(:1175-1182)。
pub fn smart_end_default(node: i32) -> &'static str {
    match node {
        n if n <= 2 => "09:40",
        n if n <= 4 => "11:40",
        n if n <= 6 => "15:40",
        n if n <= 8 => "17:40",
        n if n <= 10 => "20:40",
        _ => "22:30",
    }
}

/// org.json optInt(key, fallback): Number 截断取整; String 先整数再小数截断; 其余 fallback。
fn org_opt_int(obj: &serde_json::Map<String, serde_json::Value>, key: &str, fallback: i32) -> i32 {
    match obj.get(key) {
        Some(serde_json::Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i as i32
            } else {
                n.as_f64().map(|f| f as i32).unwrap_or(fallback)
            }
        }
        Some(serde_json::Value::String(s)) => kotlin_to_int(s)
            .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i32))
            .unwrap_or(fallback),
        _ => fallback,
    }
}

/// org.json optString(key, fallback): String 原样; Number/Bool 强转字符串; null/嵌套 fallback。
fn org_opt_string(obj: &serde_json::Map<String, serde_json::Value>, key: &str, fallback: &str) -> String {
    match obj.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        _ => fallback.to_string(),
    }
}

fn parse_edge_class(s: &str) -> Option<EdgeClass> {
    match s.to_lowercase().as_str() {
        "before" => Some(EdgeClass::Before),
        "after" => Some(EdgeClass::After),
        _ => None,
    }
}

/// timeJson → 编辑行(按数组顺序, :441-457)。任何异常 → 12 行 smart 默认。
/// 与 parse_nodes(严格、去重排序)不同: 这里保留原顺序原值, 重复/乱序交给校验器。
pub fn parse_time_slot_rows(time_json: &str) -> Vec<TimeSlotRow> {
    let fallback = || {
        (1..=12)
            .map(|node| TimeSlotRow {
                node,
                start: smart_start_default(node).to_string(),
                end: smart_end_default(node).to_string(),
                edge_class: None,
            })
            .collect::<Vec<_>>()
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(time_json) else {
        return fallback();
    };
    let Some(arr) = value.as_array() else {
        return fallback();
    };
    let mut rows = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return fallback();
        };
        rows.push(TimeSlotRow {
            node: org_opt_int(obj, "node", (i + 1) as i32),
            start: org_opt_string(obj, "start", smart_start_default((i + 1) as i32)),
            end: org_opt_string(obj, "end", smart_end_default((i + 1) as i32)),
            edge_class: parse_edge_class(&org_opt_string(obj, "edge", "")),
        });
    }
    rows
}

/// 编辑行 → timeJson(:460-473)。start/end 做 Java String.trim(<=U+0020 口径)。
pub fn build_time_json_from_rows(rows: &[TimeSlotRow]) -> String {
    let java_trim = |s: &str| s.trim_matches(|c: char| c <= '\u{0020}').to_string();
    let mut sb = String::from("[");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            sb.push(',');
        }
        sb.push_str(&format!(
            "{{\"node\":{},\"start\":{},\"end\":{}",
            row.node,
            serde_json::to_string(&java_trim(&row.start)).unwrap(),
            serde_json::to_string(&java_trim(&row.end)).unwrap()
        ));
        if let Some(edge) = row.edge_class {
            let name = match edge {
                EdgeClass::Before => "before",
                EdgeClass::After => "after",
            };
            sb.push_str(&format!(",\"edge\":\"{name}\""));
        }
        sb.push('}');
    }
    sb.push(']');
    sb
}

/// 校验结果(PeriodValidationResult:683-708), error_message 无 Context 分支文案逐字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodValidationResult {
    Valid,
    Empty,
    InvalidFormat { node: i32, raw_start: String, raw_end: String },
    EndBeforeStart { node: i32, start: String, end: String },
    InvalidData,
    DuplicateNode { node: i32 },
    Overlap { prev_node: i32, prev_end: String, next_node: i32, next_start: String },
}

impl PeriodValidationResult {
    pub fn error_message(&self) -> String {
        match self {
            Self::Valid => String::new(),
            Self::Empty => "节次列表不能为空".into(),
            Self::InvalidFormat { node, .. } => format!("第 {node} 节时间格式不正确，需为 HH:mm"),
            Self::EndBeforeStart { node, start, end } => {
                format!("第 {node} 节结束时间需晚于开始时间（当前为 {start}–{end}）")
            }
            Self::InvalidData => "作息表数据不完整或无法解析，请检查节次编号和起止时间".into(),
            Self::DuplicateNode { node } => format!("节次编号 {node} 重复，请先修正作息表"),
            Self::Overlap { prev_node, prev_end, next_node, next_start } => format!(
                "第 {prev_node} 节与第 {next_node} 节时间冲突：第 {prev_node} 节于 {prev_end} 结束，晚于第 {next_node} 节开始时间 {next_start}"
            ),
        }
    }
}

/// 身份/分钟钟面/时序校验(:711-734)。重复检测按输入序, 相邻冲突按 node 排序后检测。
pub fn validate_period_rows(rows: &[TimeSlotRow]) -> PeriodValidationResult {
    if rows.is_empty() {
        return PeriodValidationResult::Empty;
    }
    let mut seen = std::collections::HashSet::new();
    let mut parsed: Vec<(&TimeSlotRow, NaiveTime, NaiveTime)> = Vec::with_capacity(rows.len());
    for row in rows {
        if !seen.insert(row.node) {
            return PeriodValidationResult::DuplicateNode { node: row.node };
        }
        let (Some(start), Some(end)) = (parse_period_clock(&row.start), parse_period_clock(&row.end)) else {
            return PeriodValidationResult::InvalidFormat {
                node: row.node,
                raw_start: row.start.clone(),
                raw_end: row.end.clone(),
            };
        };
        if end <= start {
            return PeriodValidationResult::EndBeforeStart {
                node: row.node,
                start: row.start.clone(),
                end: row.end.clone(),
            };
        }
        parsed.push((row, start, end));
    }
    parsed.sort_by_key(|(row, _, _)| row.node);
    for w in parsed.windows(2) {
        let (prev, _, prev_end) = w[0];
        let (next, next_start, _) = w[1];
        if next_start < prev_end {
            return PeriodValidationResult::Overlap {
                prev_node: prev.node,
                prev_end: prev.end.clone(),
                next_node: next.node,
                next_start: next.start.clone(),
            };
        }
    }
    PeriodValidationResult::Valid
}

/// 持久化数据校验(:737-753): 不用编辑解析器的缺字段发明默认。
pub fn validate_time_json(time_json: &str) -> PeriodValidationResult {
    if crate::format::kotlin_is_blank(time_json) {
        return PeriodValidationResult::Empty;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(time_json) else {
        return PeriodValidationResult::InvalidData;
    };
    let Some(arr) = value.as_array() else {
        return PeriodValidationResult::InvalidData;
    };
    let mut rows = Vec::with_capacity(arr.len());
    for (index, item) in arr.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return PeriodValidationResult::InvalidData;
        };
        let node = if !obj.contains_key("node") {
            (index + 1) as i32
        } else {
            // opt("node")?.toString()?.toIntOrNull(): null → "null" 字符串 → 非法
            let raw = match &obj["node"] {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                serde_json::Value::Null => "null".to_string(),
                _ => return PeriodValidationResult::InvalidData,
            };
            match kotlin_to_int(&raw) {
                Some(n) => n,
                None => return PeriodValidationResult::InvalidData,
            }
        };
        let (Some(start), Some(end)) = (
            obj.get("start").and_then(|v| v.as_str()),
            obj.get("end").and_then(|v| v.as_str()),
        ) else {
            return PeriodValidationResult::InvalidData;
        };
        rows.push(TimeSlotRow {
            node,
            start: start.to_string(),
            end: end.to_string(),
            edge_class: None,
        });
    }
    validate_period_rows(&rows)
}

/// 无损合并(:511-577): 结果节次数 = max(双方声明, requiredNodeCount), 任何一方不被压小。
/// 同节次导入源非空时间优先; 显式源钟点(含错误)原样保留; 生成默认不得造出非法区间。
pub fn merge_most_complete(current_json: &str, incoming_json: &str, required_node_count: i32) -> String {
    let parse_nonblank = |s: &str| -> Vec<TimeSlotRow> {
        if crate::format::kotlin_is_blank(s) {
            Vec::new()
        } else {
            parse_time_slot_rows(s)
        }
    };
    let current_rows = parse_nonblank(current_json);
    let incoming_rows = parse_nonblank(incoming_json);
    fn by_node(rows: &[TimeSlotRow]) -> std::collections::HashMap<i32, &TimeSlotRow> {
        let mut m = std::collections::HashMap::new();
        for r in rows {
            m.insert(r.node, r);
        }
        m
    }
    let cur = by_node(&current_rows);
    let inc = by_node(&incoming_rows);
    let declared = current_rows
        .iter()
        .map(|r| r.node)
        .max()
        .unwrap_or(0)
        .max(incoming_rows.iter().map(|r| r.node).max().unwrap_or(0));
    if declared == 0 && required_node_count <= 0 {
        return DEFAULT_TIME_JSON.to_string();
    }
    let count = declared.max(required_node_count).max(1);
    let default_table_rows = parse_time_slot_rows(DEFAULT_TIME_JSON);
    let default_rows = by_node(&default_table_rows);
    // sourceStarts: 双方声明的有效开始钟点(导入优先), 供生成行避让后续源时间
    let mut source_starts: std::collections::BTreeMap<i32, NaiveTime> = std::collections::BTreeMap::new();
    let mut all_nodes: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
    all_nodes.extend(cur.keys().copied());
    all_nodes.extend(inc.keys().copied());
    for node in all_nodes {
        let raw = inc
            .get(&node)
            .map(|r| r.start.as_str())
            .filter(|s| !crate::format::kotlin_is_blank(s))
            .or_else(|| cur.get(&node).map(|r| r.start.as_str()))
            .unwrap_or("");
        if let Some(t) = parse_period_clock(raw) {
            source_starts.insert(node, t);
        }
    }
    let nonblank = |s: &str| -> Option<String> {
        if crate::format::kotlin_is_blank(s) { None } else { Some(s.to_string()) }
    };
    let mut rows: Vec<TimeSlotRow> = Vec::new();
    for node in 1..=count {
        let i = inc.get(&node).copied();
        let c = cur.get(&node).copied();
        let start = i.and_then(|r| nonblank(&r.start)).or_else(|| c.and_then(|r| nonblank(&r.start)));
        let end = i.and_then(|r| nonblank(&r.end)).or_else(|| c.and_then(|r| nonblank(&r.end)));
        let previous = rows.last();
        let next_start = source_starts.range(node + 1..).next().map(|(_, t)| *t);
        let fallback = imported_default(node, previous, default_rows.get(&node).copied(), next_start);
        let candidate = TimeSlotRow {
            node,
            start: start.clone().unwrap_or_else(|| fallback.start.clone()),
            end: end.clone().unwrap_or_else(|| fallback.end.clone()),
            edge_class: None,
        };
        rows.push(if (start.is_some() && end.is_some()) || fits_imported_gap(&candidate, previous, next_start) {
            candidate
        } else {
            TimeSlotRow {
                node,
                start: start.unwrap_or_default(),
                end: end.unwrap_or_default(),
                edge_class: None,
            }
        });
    }
    build_time_json_from_rows(&rows)
}

/// importedDefault(:553-568): 标准行可用则用; 否则前节结束 +10 分钟起 45 分钟; 排不下留空。
fn imported_default(
    node: i32,
    previous: Option<&TimeSlotRow>,
    standard: Option<&TimeSlotRow>,
    next_start: Option<NaiveTime>,
) -> TimeSlotRow {
    let blank = TimeSlotRow { node, start: String::new(), end: String::new(), edge_class: None };
    if let Some(std_row) = standard {
        if fits_imported_gap(std_row, previous, next_start) {
            return std_row.clone();
        }
    }
    let Some(previous_end) = previous.and_then(|p| parse_period_clock(&p.end)) else {
        return blank;
    };
    let start_minute = previous_end.num_seconds_from_midnight_pub() / 60 + 10;
    let end_minute = start_minute + 45;
    if end_minute >= 24 * 60 {
        return blank;
    }
    let generated = TimeSlotRow {
        node,
        start: minute_clock(start_minute),
        end: minute_clock(end_minute),
        edge_class: None,
    };
    if fits_imported_gap(&generated, previous, next_start) {
        generated
    } else {
        blank
    }
}

/// fitsImportedGap(:570-577)。
fn fits_imported_gap(row: &TimeSlotRow, previous: Option<&TimeSlotRow>, next_start: Option<NaiveTime>) -> bool {
    let (Some(start), Some(end)) = (parse_period_clock(&row.start), parse_period_clock(&row.end)) else {
        return false;
    };
    if end <= start || next_start.map(|ns| end > ns).unwrap_or(false) {
        return false;
    }
    let Some(previous) = previous else { return true };
    let Some(previous_end) = parse_period_clock(&previous.end) else { return false };
    start >= previous_end
}

/// LocalTime.ofSecondOfDay(minute*60).toString() — 整分零秒省略。
fn minute_clock(minute: i32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// NaiveTime 当日秒数(公共方法 num_seconds_from_midnight 在 chrono 0.4.46 为私有)。
trait SecondsOfDay {
    fn num_seconds_from_midnight_pub(&self) -> i32;
}

impl SecondsOfDay for NaiveTime {
    fn num_seconds_from_midnight_pub(&self) -> i32 {
        use chrono::Timelike;
        (self.hour() * 3600 + self.minute() * 60 + self.second()) as i32
    }
}