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

/// 严格分钟钟面 "(?:[01]\d|2[0-3]):[0-5]\d", 先 Kotlin trim(JDK 空白集,
/// U+001C 剥/U+0085 留; core-5 修 Rust trim 偏差)。TimeTableUtils.parsePeriodClock。
fn parse_period_clock(raw: &str) -> Option<NaiveTime> {
    let v = crate::format::kotlin_trim(raw);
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
    let st = parse_local_time(start_time)?;
    let et = parse_local_time(end_time)?;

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

/// org.json optString(key, fallback) 安卓 API35 生产面(TimeTableUtils.kt:450-452):
/// String 原样; Number/Bool 强转字符串; 显式 null → "null"; 对象/数组 →
/// toString 紧凑 JSON(键保插入序, 数字 numberToString, 字符串 android_quote);
/// 缺键(opt==null)才 fallback。双 oracle: audit-optstring-null.md §1。
fn org_opt_string(
    obj: &serde_json::Map<String, serde_json::Value>,
    order: &crate::wakeup::compat::orgjson::KeyOrder,
    key: &str,
    fallback: &str,
) -> String {
    match obj.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        Some(serde_json::Value::Null) => "null".to_string(),
        Some(v) => crate::wakeup::compat::orgjson::ordered_value_to_string(
            v,
            order
                .child(&[key])
                .unwrap_or(&crate::wakeup::compat::orgjson::KeyOrder::Leaf),
        ),
        None => fallback.to_string(),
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
    // 基线 JSONArray(timeJson)(:445)构造路径: 安卓 API35 词法(单引号/裸键
    // 宽容, 拒对象尾逗号/NaN/Inf, 数组尾逗号 JavaNull 占位, 尾部垃圾容忍),
    // 键插入序 LinkedHashMap。serde_json 默认 Map=BTreeMap 字母序且严格解析,
    // compat JVM 词法器对脏数据过宽, 故走 android_array_construct(修复轮 P1)。
    let Some((arr, order)) = crate::wakeup::compat::orgjson::android_array_construct(time_json)
    else {
        return fallback();
    };
    let array_orders = order.array_items();
    let mut rows = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return fallback();
        };
        let row_order = array_orders
            .get(i)
            .unwrap_or(&crate::wakeup::compat::orgjson::KeyOrder::Leaf);
        rows.push(TimeSlotRow {
            node: org_opt_int(obj, "node", (i + 1) as i32),
            start: org_opt_string(obj, row_order, "start", smart_start_default((i + 1) as i32)),
            end: org_opt_string(obj, row_order, "end", smart_end_default((i + 1) as i32)),
            edge_class: parse_edge_class(&org_opt_string(obj, row_order, "edge", "")),
        });
    }
    rows
}

/// 编辑行 → timeJson(:460-473)。row.start.trim() 是 Kotlin stdlib trim
/// (Char.isWhitespace, JDK 集含 >U+0020 的 Zs), core-5 修正 core-4 的 Java
/// String.trim(<=U+0020) 偏差, 单点 = format::kotlin_trim。
pub fn build_time_json_from_rows(rows: &[TimeSlotRow]) -> String {
    let kotlin_trim = |s: &str| crate::format::kotlin_trim(s).to_string();
    let mut sb = String::from("[");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            sb.push(',');
        }
        sb.push_str(&format!(
            "{{\"node\":{},\"start\":{},\"end\":{}",
            row.node,
            serde_json::to_string(&kotlin_trim(&row.start)).unwrap(),
            serde_json::to_string(&kotlin_trim(&row.end)).unwrap()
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
    InvalidFormat {
        node: i32,
        raw_start: String,
        raw_end: String,
    },
    EndBeforeStart {
        node: i32,
        start: String,
        end: String,
    },
    InvalidData,
    DuplicateNode {
        node: i32,
    },
    Overlap {
        prev_node: i32,
        prev_end: String,
        next_node: i32,
        next_start: String,
    },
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
        let (Some(start), Some(end)) =
            (parse_period_clock(&row.start), parse_period_clock(&row.end))
        else {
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
pub fn merge_most_complete(
    current_json: &str,
    incoming_json: &str,
    required_node_count: i32,
) -> String {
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
    let mut source_starts: std::collections::BTreeMap<i32, NaiveTime> =
        std::collections::BTreeMap::new();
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
        if crate::format::kotlin_is_blank(s) {
            None
        } else {
            Some(s.to_string())
        }
    };
    let mut rows: Vec<TimeSlotRow> = Vec::new();
    for node in 1..=count {
        let i = inc.get(&node).copied();
        let c = cur.get(&node).copied();
        let start = i
            .and_then(|r| nonblank(&r.start))
            .or_else(|| c.and_then(|r| nonblank(&r.start)));
        let end = i
            .and_then(|r| nonblank(&r.end))
            .or_else(|| c.and_then(|r| nonblank(&r.end)));
        let previous = rows.last();
        let next_start = source_starts.range(node + 1..).next().map(|(_, t)| *t);
        let fallback =
            imported_default(node, previous, default_rows.get(&node).copied(), next_start);
        let candidate = TimeSlotRow {
            node,
            start: start.clone().unwrap_or_else(|| fallback.start.clone()),
            end: end.clone().unwrap_or_else(|| fallback.end.clone()),
            edge_class: None,
        };
        rows.push(
            if (start.is_some() && end.is_some())
                || fits_imported_gap(&candidate, previous, next_start)
            {
                candidate
            } else {
                TimeSlotRow {
                    node,
                    start: start.unwrap_or_default(),
                    end: end.unwrap_or_default(),
                    edge_class: None,
                }
            },
        );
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
    let blank = TimeSlotRow {
        node,
        start: String::new(),
        end: String::new(),
        edge_class: None,
    };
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
fn fits_imported_gap(
    row: &TimeSlotRow,
    previous: Option<&TimeSlotRow>,
    next_start: Option<NaiveTime>,
) -> bool {
    let (Some(start), Some(end)) = (parse_period_clock(&row.start), parse_period_clock(&row.end))
    else {
        return false;
    };
    if end <= start || next_start.map(|ns| end > ns).unwrap_or(false) {
        return false;
    }
    let Some(previous) = previous else {
        return true;
    };
    let Some(previous_end) = parse_period_clock(&previous.end) else {
        return false;
    };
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

// ---- 渲染/预览/边缘节次层(core-4 单元 8b, TimeTableUtils.kt 其余纯函数) ----

/// formatTime(:146-147): 恒 HH:mm。
fn format_time(t: NaiveTime) -> String {
    use chrono::Timelike;
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// java.time.LocalTime.parse(ISO_LOCAL_TIME) 的单点对位: `HH:mm[:ss[.fffffffff]]`。
/// 时/分/秒恒两位补零; 秒段后可跟小数秒, 小数点后 0..=9 位数字。
/// JDK 17.0.18 探针(修复批 B2 单元 G1): "08:00:00.5" 合法, "08:00:00." 合法(零位小数),
/// "08:00:00.1234567890" 十位拒绝, "8:00"/"08:0"/"08:00.5"/"08:00:00,5"/"08:00:60"/"24:00" 全拒。
/// chrono 0.4 的 %H:%M 接受单数字时分且拒小数秒, 与 JDK 口径不同, 故不借 chrono 格式串。
pub fn parse_local_time(s: &str) -> Option<NaiveTime> {
    let bytes = s.as_bytes();
    let pair = |i: usize| -> Option<u32> {
        let (hi, lo) = (*bytes.get(i)?, *bytes.get(i + 1)?);
        if !hi.is_ascii_digit() || !lo.is_ascii_digit() {
            return None;
        }
        Some((hi - b'0') as u32 * 10 + (lo - b'0') as u32)
    };
    if bytes.len() < 5 || bytes[2] != b':' {
        return None;
    }
    let hour = pair(0)?;
    let minute = pair(3)?;
    let mut second = 0u32;
    let mut nano = 0u32;
    if bytes.len() > 5 {
        if bytes.get(5) != Some(&b':') {
            return None;
        }
        second = pair(6)?;
        if bytes.len() > 8 {
            if bytes.get(8) != Some(&b'.') {
                return None;
            }
            let frac = &bytes[9..];
            if frac.len() > 9 {
                return None;
            }
            let mut value = 0u32;
            for digit in frac {
                if !digit.is_ascii_digit() {
                    return None;
                }
                value = value * 10 + (digit - b'0') as u32;
            }
            nano = value * 10u32.pow(9 - frac.len() as u32);
        }
    }
    NaiveTime::from_hms_nano_opt(hour, minute, second, nano)
}

/// LocalTime.toString: 零秒省略秒段。
fn local_time_to_string(t: NaiveTime) -> String {
    use chrono::Timelike;
    if t.second() == 0 {
        format!("{:02}:{:02}", t.hour(), t.minute())
    } else {
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    }
}

/// 渲染槽位(ui/component/CourseTableView.kt:113-130 TimeSlot)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSlot {
    pub label: String,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub display_start: String,
    pub display_end: String,
    pub node_start: i32,
    pub node_end: i32,
}

impl TimeSlot {
    pub fn time_string(&self) -> String {
        format!("{}-{}", self.display_start, self.display_end)
    }

    /// 渲染期占位节次: label 为空即占位行(:124-129)。
    pub fn is_placeholder(&self) -> bool {
        self.label.is_empty()
    }
}

/// timeSlotsFor(:103-121): 每节独立一行; parseNodes 失败 → 空(不是编辑层 12 行兜底)。
pub fn time_slots_for(time_json: &str) -> Vec<TimeSlot> {
    parse_nodes(time_json)
        .into_iter()
        .map(|n| TimeSlot {
            label: n.node.to_string(),
            start: n.start,
            end: n.end,
            display_start: format_time(n.start),
            display_end: format_time(n.end),
            node_start: n.node,
            node_end: n.node,
        })
        .collect()
}

/// courseTimeParts(:134-144): ownTime 且双时间非空白 → 原样返回(不归一);
/// 否则取首节 start 与末节 end, 任一缺 → None。
pub fn course_time_parts(
    course_start_node: i32,
    course_step: i32,
    time_json: &str,
    own_time: bool,
    start_time: &str,
    end_time: &str,
) -> Option<(String, String)> {
    if own_time
        && !crate::format::kotlin_is_blank(start_time)
        && !crate::format::kotlin_is_blank(end_time)
    {
        return Some((start_time.to_string(), end_time.to_string()));
    }
    let nodes = parse_nodes(time_json);
    if nodes.is_empty() {
        return None;
    }
    let end_node = course_start_node + course_step - 1;
    let first = nodes.iter().find(|n| n.node == course_start_node)?;
    let last = nodes.iter().find(|n| n.node == end_node)?;
    Some((format_time(first.start), format_time(last.end)))
}

/// courseTimeString(:127-130)。
pub fn course_time_string(
    course_start_node: i32,
    course_step: i32,
    time_json: &str,
    own_time: bool,
    start_time: &str,
    end_time: &str,
) -> Option<String> {
    course_time_parts(
        course_start_node,
        course_step,
        time_json,
        own_time,
        start_time,
        end_time,
    )
    .map(|(a, b)| format!("{a}-{b}"))
}

/// timeToFractionalRows(:198-221): 行坐标小数(1.0 = 一整行)。
/// 槽内 → 行下标 + 分钟比例; 空隙 → 下一行顶端; 界外 → 0 / 槽位总数; 退化 → None。
pub fn time_to_fractional_rows(
    start_time: &str,
    end_time: &str,
    slots: &[TimeSlot],
) -> Option<(f32, f32)> {
    if slots.is_empty() {
        return None;
    }
    let st = parse_local_time(start_time)?;
    let et = parse_local_time(end_time)?;
    if et <= st {
        return None;
    }
    let minutes_between = |a: NaiveTime, b: NaiveTime| -> i32 {
        (b.num_seconds_from_midnight_pub() - a.num_seconds_from_midnight_pub()) / 60
    };
    let pos = |t: NaiveTime| -> f32 {
        if t <= slots.first().unwrap().start {
            0.0
        } else if t >= slots.last().unwrap().end {
            slots.len() as f32
        } else if let Some(i) = slots.iter().position(|s| t >= s.start && t <= s.end) {
            let dur = minutes_between(slots[i].start, slots[i].end).max(1);
            i as f32 + minutes_between(slots[i].start, t) as f32 / dur as f32
        } else {
            // 空隙: 全部归属下一行顶端
            slots.iter().position(|s| s.start > t).unwrap() as f32
        }
    };
    let start_frac = pos(st);
    let end_frac = pos(et);
    if end_frac <= start_frac {
        return None;
    }
    Some((start_frac, end_frac))
}

/// 占位行权重可见下限(:233)。
pub const PLACEHOLDER_MIN_WEIGHT: f32 = 0.36;

/// 渲染期槽位方案(:260): weights 全 None = 全标准行等高。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderSlotPlan {
    pub slots: Vec<TimeSlot>,
    pub slot_weights: Option<Vec<f32>>,
}

/// buildRenderSlotPlan(:276-277): 基槽位 = timeSlotsFor(timeJson)。
pub fn build_render_slot_plan(courses: &[crate::model::Course], time_json: &str) -> RenderSlotPlan {
    build_render_slot_plan_with_base(courses, time_json, time_slots_for(time_json))
}

/// buildRenderSlotPlan(:284-347): 课尾终止在空隙内(leftEnd < et <= rightStart)时合成占位行,
/// 范围 = 各溢出课贪心并包(起点最小, 终点最大); 占位行权重 = 自身分钟 / 左邻行分钟,
/// 下限 PLACEHOLDER_MIN_WEIGHT。渲染期产物, 绝不写回 timeJson。
pub fn build_render_slot_plan_with_base(
    courses: &[crate::model::Course],
    _time_json: &str,
    base: Vec<TimeSlot>,
) -> RenderSlotPlan {
    if base.is_empty() {
        return RenderSlotPlan {
            slots: base,
            slot_weights: None,
        };
    }
    // 空隙下标 → (占位起点, 占位终点)
    let mut placeholder_by_gap: std::collections::HashMap<usize, (NaiveTime, NaiveTime)> =
        std::collections::HashMap::new();
    for c in courses {
        if !c.own_time {
            continue;
        }
        let (Some(st), Some(et)) = (
            parse_local_time(&c.start_time),
            parse_local_time(&c.end_time),
        ) else {
            continue;
        };
        if et <= st {
            continue;
        }
        for gi in 0..base.len() - 1 {
            let left_end = base[gi].end;
            let right_start = base[gi + 1].start;
            if et > left_end && et <= right_start {
                placeholder_by_gap
                    .entry(gi)
                    .and_modify(|cur| {
                        cur.0 = cur.0.min(left_end);
                        cur.1 = cur.1.max(et);
                    })
                    .or_insert((left_end, et));
            }
        }
    }
    if placeholder_by_gap.is_empty() {
        return RenderSlotPlan {
            slots: base,
            slot_weights: None,
        };
    }
    let minutes = |a: NaiveTime, b: NaiveTime| -> i32 {
        ((b.num_seconds_from_midnight_pub() - a.num_seconds_from_midnight_pub()) / 60).max(1)
    };
    let mut out = Vec::new();
    let mut weights = Vec::new();
    for (i, slot) in base.iter().enumerate() {
        out.push(slot.clone());
        weights.push(1.0f32);
        if let Some((lo, hi)) = placeholder_by_gap.get(&i) {
            out.push(TimeSlot {
                label: String::new(),
                start: *lo,
                end: *hi,
                display_start: format_time(*lo),
                display_end: format_time(*hi),
                node_start: slot.node_end,
                node_end: slot.node_end,
            });
            weights.push(
                (minutes(*lo, *hi) as f32 / minutes(slot.start, slot.end) as f32)
                    .max(PLACEHOLDER_MIN_WEIGHT),
            );
        }
    }
    RenderSlotPlan {
        slots: out,
        slot_weights: Some(weights),
    }
}

/// parseFlexibleLocalTime(:1030-1040): split(':') 至少 2 段; 秒段不可解析 → 0(基线 ?: 0 怪癖)。
fn parse_flexible_local_time(raw: &str) -> Option<NaiveTime> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let hour = crate::format::kotlin_to_int(parts[0])?;
    let minute = crate::format::kotlin_to_int(parts[1])?;
    let second = parts
        .get(2)
        .and_then(|s| crate::format::kotlin_to_int(s))
        .unwrap_or(0);
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
        return None;
    }
    NaiveTime::from_hms_opt(hour as u32, minute as u32, second as u32)
}

/// effectiveCourseTime(:1008-1028): irregular → 自带覆盖时间(toString 归一);
/// step<=0 / endNode 溢出 Int / 节次缺行 → None, 不静默给值。
pub fn effective_course_time(
    is_irregular_time: bool,
    start_time: &str,
    end_time: &str,
    start_node: i32,
    step: i32,
    time_json: &str,
) -> Option<(String, String)> {
    if is_irregular_time {
        let s = parse_flexible_local_time(start_time)?;
        let e = parse_flexible_local_time(end_time)?;
        return Some((local_time_to_string(s), local_time_to_string(e)));
    }
    if step <= 0 {
        return None;
    }
    let end_node = start_node as i64 + step as i64 - 1;
    if end_node < i32::MIN as i64 || end_node > i32::MAX as i64 {
        return None;
    }
    let nodes = parse_nodes(time_json);
    let first = nodes.iter().find(|n| n.node == start_node)?;
    let last = nodes.iter().find(|n| n.node == end_node as i32)?;
    Some((format_time(first.start), format_time(last.end)))
}

/// 预览里单门课程的时间变化行(:1097-1108)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseTimeChange {
    pub course_id: i64,
    pub course_name: String,
    pub start_node: i32,
    pub step: i32,
    pub old_time: Option<String>,
    pub new_time: Option<String>,
    pub changed_nodes: Vec<i32>,
}

/// 预览结果(:1111-1114)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodTablePreview {
    pub changed_courses: Vec<CourseTimeChange>,
    pub unchanged_count: usize,
}

/// previewPeriodTableChange(:1126-1164): 逐节 (start,end) 对比, 任一节变了即变;
/// ownTime/isIrregularTime 课不参与解释(既不算变化也不算无变化)。
pub fn preview_period_table_change(
    old_time_json: &str,
    new_time_json: &str,
    courses: &[crate::model::Course],
) -> PeriodTablePreview {
    let mut changed = Vec::new();
    let mut unchanged = 0usize;
    let old_nodes = parse_nodes(old_time_json);
    let new_nodes = parse_nodes(new_time_json);
    let node_time = |nodes: &[NodeTime], n: i32| -> Option<(String, String)> {
        nodes
            .iter()
            .find(|x| x.node == n)
            .map(|x| (format_time(x.start), format_time(x.end)))
    };
    for c in courses {
        if c.own_time || c.is_irregular_time() {
            continue;
        }
        let end_node = c.start_node + c.step - 1;
        let mut changed_nodes = Vec::new();
        let mut n = c.start_node;
        while n <= end_node {
            if node_time(&old_nodes, n) != node_time(&new_nodes, n) {
                changed_nodes.push(n);
            }
            n += 1;
        }
        let old_parts = course_time_parts(c.start_node, c.step, old_time_json, false, "", "");
        let new_parts = course_time_parts(c.start_node, c.step, new_time_json, false, "", "");
        if changed_nodes.is_empty() {
            unchanged += 1;
        } else {
            changed.push(CourseTimeChange {
                course_id: c.id,
                course_name: c.course_name.clone(),
                start_node: c.start_node,
                step: c.step,
                old_time: old_parts.map(|(a, b)| format!("{a}-{b}")),
                new_time: new_parts.map(|(a, b)| format!("{a}-{b}")),
                changed_nodes,
            });
        }
    }
    PeriodTablePreview {
        changed_courses: changed,
        unchanged_count: unchanged,
    }
}

/// maxContiguousFromOne(:919-925): 标准行(edge 恒非标准) 1..N 最大连续 N。
fn max_contiguous_from_one(rows: &[TimeSlotRow]) -> i32 {
    let standard: std::collections::HashSet<i32> = rows
        .iter()
        .filter(|r| r.edge_class.is_none())
        .map(|r| r.node)
        .collect();
    if !standard.contains(&1) {
        return 0;
    }
    let mut n = 1;
    while standard.contains(&(n + 1)) {
        n += 1;
    }
    n
}

/// maxStandardNode(:1043)。
pub fn max_standard_node(time_json: &str) -> i32 {
    max_contiguous_from_one(&parse_time_slot_rows(time_json))
}

/// insertEdgeNode(:935-949): Before 无前置 = 0 否则 min-1; After 无后置 = maxStd+1 否则 max+1。
pub fn insert_edge_node(time_json: &str, edge_class: EdgeClass, start: &str, end: &str) -> String {
    let rows = parse_time_slot_rows(time_json);
    let new_node = match edge_class {
        EdgeClass::Before => {
            let existing: Vec<i32> = rows
                .iter()
                .filter(|r| r.edge_class == Some(EdgeClass::Before))
                .map(|r| r.node)
                .collect();
            if existing.is_empty() {
                0
            } else {
                existing.iter().min().unwrap() - 1
            }
        }
        EdgeClass::After => {
            let max_std = max_contiguous_from_one(&rows);
            let existing: Vec<i32> = rows
                .iter()
                .filter(|r| r.edge_class == Some(EdgeClass::After))
                .map(|r| r.node)
                .collect();
            if existing.is_empty() {
                max_std + 1
            } else {
                existing.iter().max().unwrap() + 1
            }
        }
    };
    let mut all = rows;
    all.push(TimeSlotRow {
        node: new_node,
        start: start.to_string(),
        end: end.to_string(),
        edge_class: Some(edge_class),
    });
    build_time_json_from_rows(&all)
}

/// removeEdgeNodeIfUnused(:956-962): 仅边缘且无课程引用才回收, 否则原样。
pub fn remove_edge_node_if_unused(
    time_json: &str,
    edge_node: i32,
    used_nodes: &std::collections::HashSet<i32>,
) -> String {
    let rows = parse_time_slot_rows(time_json);
    let Some(target) = rows.iter().find(|r| r.node == edge_node) else {
        return time_json.to_string();
    };
    if target.edge_class.is_none() || used_nodes.contains(&edge_node) {
        return time_json.to_string();
    }
    build_time_json_from_rows(
        &rows
            .into_iter()
            .filter(|r| r.node != edge_node)
            .collect::<Vec<_>>(),
    )
}

/// edgeNodesOf(:986-994): Before 降序, After 升序。
pub fn edge_nodes_of(time_json: &str, edge_class: EdgeClass) -> Vec<i32> {
    let mut nodes: Vec<i32> = parse_time_slot_rows(time_json)
        .iter()
        .filter(|r| r.edge_class == Some(edge_class))
        .map(|r| r.node)
        .collect();
    match edge_class {
        EdgeClass::Before => nodes.sort_unstable_by(|a, b| b.cmp(a)),
        EdgeClass::After => nodes.sort_unstable(),
    }
    nodes
}

/// reclaimUnusedEdgeNodes(:970-979): 先 Before 后 After 逐个回收未引用边缘节点。
pub fn reclaim_unused_edge_nodes(
    time_json: &str,
    used_nodes: &std::collections::HashSet<i32>,
) -> String {
    let mut json = time_json.to_string();
    for n in edge_nodes_of(&json, EdgeClass::Before) {
        json = remove_edge_node_if_unused(&json, n, used_nodes);
    }
    for n in edge_nodes_of(&json, EdgeClass::After) {
        json = remove_edge_node_if_unused(&json, n, used_nodes);
    }
    json
}

/// 候选节次(:1047-1056)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeCandidate {
    pub node: i32,
    pub start: String,
    pub end: String,
    pub exists: bool,
}

impl EdgeCandidate {
    /// 候选归属: node <= 0 → Before, 否则 After(:1054-1055)。
    pub fn edge_class(&self) -> EdgeClass {
        if self.node <= 0 {
            EdgeClass::Before
        } else {
            EdgeClass::After
        }
    }
}

/// edgeCandidates(:1063-1075): Before 组升序 + After 组升序, 每组含紧贴边界的一个新建候选。
pub fn edge_candidates(time_json: &str) -> Vec<EdgeCandidate> {
    let rows = parse_time_slot_rows(time_json);
    let mut before: Vec<&TimeSlotRow> = rows
        .iter()
        .filter(|r| r.edge_class == Some(EdgeClass::Before))
        .collect();
    before.sort_by_key(|r| r.node);
    let mut after: Vec<&TimeSlotRow> = rows
        .iter()
        .filter(|r| r.edge_class == Some(EdgeClass::After))
        .collect();
    after.sort_by_key(|r| r.node);
    let max_std = max_contiguous_from_one(&rows);
    let new_before = before.first().map(|r| r.node).unwrap_or(1) - 1;
    let new_after = after.last().map(|r| r.node).unwrap_or(max_std) + 1;
    let existing = |r: &TimeSlotRow| EdgeCandidate {
        node: r.node,
        start: r.start.clone(),
        end: r.end.clone(),
        exists: true,
    };
    let mut out = vec![EdgeCandidate {
        node: new_before,
        start: String::new(),
        end: String::new(),
        exists: false,
    }];
    out.extend(before.iter().map(|r| existing(r)));
    out.extend(after.iter().map(|r| existing(r)));
    out.push(EdgeCandidate {
        node: new_after,
        start: String::new(),
        end: String::new(),
        exists: false,
    });
    out
}

/// remapCourseNodes(:587-606, issue#28 P3): 节次编号只是旧表绝对时间窗的载体 —
/// 取课程首节旧表 start 与末节旧表 end, 在新表找重叠区间(首节 = 第一个 end 晚于
/// 课程起点的节, 末节 = 最后一个 start 早于课程终点的节, 字符串字典序比较)。
/// 旧表缺锚行 / 新表无重叠 → 原值(孤儿课不猜不丢)。
pub fn remap_course_nodes(
    start_node: i32,
    step: i32,
    old_time_json: &str,
    new_time_json: &str,
) -> (i32, i32) {
    if start_node < 1 || step < 1 {
        return (start_node, step);
    }
    let mut old_rows = parse_time_slot_rows(old_time_json);
    old_rows.sort_by_key(|r| r.node);
    let mut new_rows = parse_time_slot_rows(new_time_json);
    new_rows.sort_by_key(|r| r.node);
    let old_start = old_rows
        .iter()
        .find(|r| r.node == start_node)
        .map(|r| r.start.clone())
        .unwrap_or_default();
    let old_end = old_rows
        .iter()
        .find(|r| r.node == start_node + step - 1)
        .map(|r| r.end.clone())
        .unwrap_or_default();
    if crate::format::kotlin_is_blank(&old_start) || crate::format::kotlin_is_blank(&old_end) {
        return (start_node, step);
    }
    let Some(first_idx) = new_rows.iter().position(|r| r.end > old_start) else {
        return (start_node, step);
    };
    let Some(last_idx) = new_rows.iter().rposition(|r| r.start < old_end) else {
        return (start_node, step);
    };
    if last_idx < first_idx {
        return (start_node, step);
    }
    let first_node = new_rows[first_idx].node;
    let last_node = new_rows[last_idx].node;
    (first_node, (last_node - first_node + 1).max(1))
}

/// updateEdgeNodeTimes(:1081-1088): 仅 edgeClass != null 的行可改; 否则原样返回入参。
pub fn update_edge_node_times(time_json: &str, node: i32, start: &str, end: &str) -> String {
    let rows = parse_time_slot_rows(time_json);
    let Some(target) = rows.iter().find(|r| r.node == node) else {
        return time_json.to_string();
    };
    if target.edge_class.is_none() {
        return time_json.to_string();
    }
    let updated: Vec<TimeSlotRow> = rows
        .into_iter()
        .map(|mut r| {
            if r.node == node {
                r.start = start.to_string();
                r.end = end.to_string();
            }
            r
        })
        .collect();
    build_time_json_from_rows(&updated)
}
/// PeriodTableEdgeRemapping.kt:7-39 逐行直译 — 增标准节导致 After 节号平移时
/// 保边缘课身份。等量按序配对(时钟非稳定身份, 同稿改钟仍按组内序迁移);
/// 缺边只迁幸存的唯一时钟匹配, 防把被删边缘的课挂到邻位。
pub fn remap_renumbered_edge_courses(
    courses: &[crate::model::Course],
    old_time_json: &str,
    new_time_json: &str,
) -> Vec<crate::model::Course> {
    let old_edges: Vec<TimeSlotRow> = parse_time_slot_rows(old_time_json)
        .into_iter()
        .filter(|r| r.edge_class.is_some())
        .collect();
    if old_edges.is_empty() {
        return courses.to_vec();
    }
    let new_edges: Vec<TimeSlotRow> = parse_time_slot_rows(new_time_json)
        .into_iter()
        .filter(|r| r.edge_class.is_some())
        .collect();
    let mut identities: std::collections::HashMap<i32, i32> = std::collections::HashMap::new();
    // EdgeClass.entries 序 = Before, After。
    for direction in [EdgeClass::Before, EdgeClass::After] {
        let mut previous: Vec<&TimeSlotRow> = old_edges
            .iter()
            .filter(|r| r.edge_class == Some(direction))
            .collect();
        previous.sort_by_key(|r| r.node);
        let mut next: Vec<&TimeSlotRow> = new_edges
            .iter()
            .filter(|r| r.edge_class == Some(direction))
            .collect();
        next.sort_by_key(|r| r.node);
        if previous.len() == next.len() {
            for (old, updated) in previous.iter().zip(next.iter()) {
                identities.insert(old.node, updated.node);
            }
        } else {
            for old in &previous {
                let matches: Vec<&TimeSlotRow> = next
                    .iter()
                    .filter(|n| n.start == old.start && n.end == old.end)
                    .copied()
                    .collect();
                if let [single] = matches.as_slice() {
                    identities.insert(old.node, single.node);
                }
            }
        }
    }
    courses
        .iter()
        .map(|course| {
            if !course.is_irregular_node || course.step < 1 {
                return course.clone();
            }
            let Some(&start) = identities.get(&course.start_node) else {
                return course.clone();
            };
            let Some(&end) = identities.get(&(course.start_node + course.step - 1)) else {
                return course.clone();
            };
            if end - start + 1 != course.step {
                return course.clone();
            }
            crate::model::Course {
                start_node: start,
                ..course.clone()
            }
        })
        .collect()
}

/// isPeriodTableValid(:755-756)。
pub fn is_period_table_valid(time_json: &str) -> bool {
    matches!(validate_time_json(time_json), PeriodValidationResult::Valid)
}

/// sanitizeTimeJsonForDisplayUncached(:766-782): 仅格式化归一, 真实钟面/身份/
/// 元数据永不改。有效钟面且首尾有空白 → Kotlin trim 剥; 无效值原样可诊断;
/// 非字符串 start/end 不动; 解析失败原样返回。键序保持文本插入序。
/// 平台缝: 安卓 JSONArray.toString() 输出 HashMap 桶序, 此处保插入序 —
/// 语义等价(键集合与值不变), 偏差记录见 task-core-5-report。
pub fn sanitize_time_json_for_display(time_json: &str) -> String {
    let Some((value, order)) = crate::wakeup::compat::orgjson::strict_value_ordered(time_json)
    else {
        return time_json.to_string();
    };
    let serde_json::Value::Array(items) = &value else {
        return time_json.to_string();
    };
    let array_orders = order.array_items();
    let mut changed = false;
    let mut rendered: Vec<String> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let child = array_orders
            .get(index)
            .unwrap_or(&crate::wakeup::compat::orgjson::KeyOrder::Leaf);
        let Some(obj) = item.as_object() else {
            // 非对象元素仍进 array.toString()(基线 optJSONObject ?: continue 只
            // 跳过改写, 序列化保留全部元素): JSONStringer.value 面 — 字符串带
            // 引号、数字 numberToString、键保插入序(vts-fold :1168 收口)。
            rendered.push(crate::wakeup::compat::orgjson::value_to_string_ordered(
                item, child,
            ));
            continue;
        };
        let mut entries: Vec<(String, serde_json::Value)> = Vec::new();
        for (key, _) in child.object_entries() {
            let Some(v) = obj.get(key) else { continue };
            let mut value = v.clone();
            if (key == "start" || key == "end") && changed_flag_trim(v, &mut value) {
                changed = true;
            }
            entries.push((key.clone(), value));
        }
        rendered.push(render_object(&entries, child));
    }
    if !changed {
        return time_json.to_string();
    }
    format!("[{}]", rendered.join(","))
}

/// start/end 值: 字符串原语 + 有效钟面 + raw != kotlin_trim(raw) → 改写。
fn changed_flag_trim(v: &serde_json::Value, out: &mut serde_json::Value) -> bool {
    let serde_json::Value::String(raw) = v else {
        return false;
    };
    if parse_period_clock(raw).is_none() {
        return false;
    }
    let trimmed = crate::format::kotlin_trim(raw);
    if trimmed == raw {
        return false;
    }
    *out = serde_json::Value::String(trimmed.to_string());
    true
}

/// 对象紧凑渲染(org.json JSONObject.toString 无空白), 键序按传入序。
/// vts-fold: 键 android_quote('/' 恒转义), 值 JSONStringer.value 面
/// (字符串带引号/数字 numberToString), 嵌套容器键序经 child 子树保留,
/// 复用 orgjson 序列化单点禁 serde 复制。
fn render_object(
    entries: &[(String, serde_json::Value)],
    order: &crate::wakeup::compat::orgjson::KeyOrder,
) -> String {
    let parts: Vec<String> = entries
        .iter()
        .map(|(k, v)| {
            format!(
                "{}:{}",
                crate::wakeup::compat::orgjson::android_quote(k),
                crate::wakeup::compat::orgjson::value_to_string_ordered(
                    v,
                    order
                        .child(&[k])
                        .unwrap_or(&crate::wakeup::compat::orgjson::KeyOrder::Leaf),
                ),
            )
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

/// findConflictForSlot(:785-813): 单节实时冲突检测。双空白豁免; 重复 node →
/// DuplicateNode; 坏钟面 → InvalidFormat; end<=start → EndBeforeStart;
/// 前后最近非空白邻节判 Overlap。无冲突/未知 node → None。
pub fn find_conflict_for_slot(
    rows: &[TimeSlotRow],
    target_node: i32,
) -> Option<PeriodValidationResult> {
    let blank = crate::format::kotlin_is_blank;
    let target = rows.iter().find(|r| r.node == target_node)?;
    if blank(&target.start) && blank(&target.end) {
        return None;
    }
    if rows.iter().filter(|r| r.node == target_node).count() > 1 {
        return Some(PeriodValidationResult::DuplicateNode { node: target_node });
    }
    let start = parse_period_clock(&target.start);
    let end = parse_period_clock(&target.end);
    let (Some(start), Some(end)) = (start, end) else {
        return Some(PeriodValidationResult::InvalidFormat {
            node: target.node,
            raw_start: target.start.clone(),
            raw_end: target.end.clone(),
        });
    };
    if end <= start {
        return Some(PeriodValidationResult::EndBeforeStart {
            node: target.node,
            start: target.start.clone(),
            end: target.end.clone(),
        });
    }
    let others: Vec<&TimeSlotRow> = rows
        .iter()
        .filter(|r| r.node != target_node && !blank(&r.start) && !blank(&r.end))
        .collect();
    let prev = others
        .iter()
        .filter(|r| r.node < target_node)
        .max_by_key(|r| r.node);
    if let Some(prev) = prev {
        if let Some(p_end) = parse_period_clock(&prev.end) {
            if start < p_end {
                return Some(PeriodValidationResult::Overlap {
                    prev_node: prev.node,
                    prev_end: prev.end.clone(),
                    next_node: target.node,
                    next_start: target.start.clone(),
                });
            }
        }
    }
    let next = others
        .iter()
        .filter(|r| r.node > target_node)
        .min_by_key(|r| r.node);
    if let Some(next) = next {
        if let Some(n_start) = parse_period_clock(&next.start) {
            if n_start < end {
                return Some(PeriodValidationResult::Overlap {
                    prev_node: target.node,
                    prev_end: target.end.clone(),
                    next_node: next.node,
                    next_start: next.start.clone(),
                });
            }
        }
    }
    None
}

/// isTimeSlotOrderValid(:815-828): node 去重 + 双空白行豁免 + 按列表序
/// start<end 且 start>=previousEnd。
pub fn is_time_slot_order_valid(rows: &[TimeSlotRow]) -> bool {
    let blank = crate::format::kotlin_is_blank;
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        if !seen.insert(row.node) {
            return false;
        }
    }
    let mut previous_end: Option<NaiveTime> = None;
    for row in rows {
        if blank(&row.start) && blank(&row.end) {
            continue;
        }
        let (Some(start), Some(end)) =
            (parse_period_clock(&row.start), parse_period_clock(&row.end))
        else {
            return false;
        };
        if start >= end {
            return false;
        }
        if let Some(prev) = previous_end {
            if start < prev {
                return false;
            }
        }
        previous_end = Some(end);
    }
    true
}

/// reorderTimeSlotRows(TimeTableUtils.kt:677-681): 拖拽排序唯一变换出口。
/// 不变量: 返回值第 i 行 node == i+1 — 下游 remap/存盘全部按 node 定位,
/// 只挪列表不重编号则 parse+sort 后顺序回老样。越界/自换位原样返回(不重编号)。
pub fn reorder_time_slot_rows(
    rows: &[TimeSlotRow],
    from_index: usize,
    to_index: usize,
) -> Vec<TimeSlotRow> {
    if from_index >= rows.len() || to_index >= rows.len() || from_index == to_index {
        return rows.to_vec();
    }
    let mut moved = rows.to_vec();
    let row = moved.remove(from_index);
    moved.insert(to_index, row);
    moved
        .into_iter()
        .enumerate()
        .map(|(i, row)| TimeSlotRow {
            node: i as i32 + 1,
            ..row
        })
        .collect()
}

/// canReorderTimeSlot(TimeTableUtils.kt:837-855): 拖拽落点两层防呆。
/// 1) 时间序 — 填了起止的行按 start 非降序, 空白行豁免;
/// 2) 多节次课连续性 — 显式排列表算旧 node → 新 node 置换(禁复用
///    reorderTimeSlotRows 输出自映射: 已重编号会得恒等置换, 校验静默永真)。
///    课程 startNode 是旧 node 坐标系; ownTime 或 step<=1 的课程不参与。
pub fn can_reorder_time_slot(
    rows: &[TimeSlotRow],
    from_index: usize,
    to_index: usize,
    courses: &[crate::model::Course],
) -> bool {
    if from_index >= rows.len() || to_index >= rows.len() {
        return false;
    }
    if !is_time_slot_order_valid(&reorder_time_slot_rows(rows, from_index, to_index)) {
        return false;
    }
    if from_index == to_index {
        return true;
    }
    // permutation[旧索引] = 新索引; map key 用 1-based node 号, 与 Course.start_node 同坐标系。
    let mut permutation: Vec<usize> = (0..rows.len()).collect();
    let moved = permutation.remove(from_index);
    permutation.insert(to_index, moved);
    let old_node_to_new_node: std::collections::HashMap<i32, i32> = (0..rows.len())
        .map(|i| (i as i32 + 1, permutation[i] as i32 + 1))
        .collect();
    !courses.iter().any(|course| {
        if course.own_time || course.step <= 1 {
            return false;
        }
        let mapped: Vec<i32> = (course.start_node..course.start_node + course.step)
            .filter_map(|node| old_node_to_new_node.get(&node).copied())
            .collect();
        let Some(min_mapped) = mapped.iter().min().copied() else {
            return false;
        };
        let Some(max_mapped) = mapped.iter().max().copied() else {
            return false;
        };
        let mapped_set: std::collections::HashSet<i32> = mapped.iter().copied().collect();
        let range_set: std::collections::HashSet<i32> = (min_mapped..=max_mapped).collect();
        mapped.len() as i32 == course.step && mapped_set != range_set
    })
}

// ===== 手动节次编辑器生命周期(TimeTableUtils.kt:369/484/611-668/870-880) =====

/// Kotlin 编辑器行(:369): 第五字段 pendingManualInsertion 是存储字段,
/// 默认值 start.isBlank||end.isBlank。updateManualRowTime 完成失败(回绕钟面)
/// 时保持 true, 已确立卡改成非法钟面保持 false — 无法从钟面纯派生。
/// core TimeSlotRow 四字段不动(jw 四字段字面量构造禁破坏),
/// 编辑器生命周期以本包装类型承载存储 flag。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualEditorRow {
    pub row: TimeSlotRow,
    pub pending_manual_insertion: bool,
}

impl From<TimeSlotRow> for ManualEditorRow {
    /// Kotlin 数据类第五字段默认值(:369)。
    fn from(row: TimeSlotRow) -> Self {
        let pending_manual_insertion =
            crate::format::kotlin_is_blank(&row.start) || crate::format::kotlin_is_blank(&row.end);
        Self {
            row,
            pending_manual_insertion,
        }
    }
}

/// renumberManualRows(:619-630): 标准行重编 1..N; Before 保身份按 node 排序;
/// After 顺延标准上界; 未完成卡(存储 flag)留尾部, 顺序 =
/// before + established + after + unfinished。
fn renumber_manual_rows(rows: &[ManualEditorRow]) -> Vec<ManualEditorRow> {
    let standard: Vec<ManualEditorRow> = rows
        .iter()
        .filter(|r| r.row.edge_class.is_none())
        .enumerate()
        .map(|(index, r)| ManualEditorRow {
            row: TimeSlotRow {
                node: index as i32 + 1,
                ..r.row.clone()
            },
            ..r.clone()
        })
        .collect();
    let mut before: Vec<ManualEditorRow> = rows
        .iter()
        .filter(|r| r.row.edge_class == Some(EdgeClass::Before))
        .cloned()
        .collect();
    before.sort_by_key(|r| r.row.node);
    let mut after: Vec<ManualEditorRow> = rows
        .iter()
        .filter(|r| r.row.edge_class == Some(EdgeClass::After))
        .cloned()
        .collect();
    after.sort_by_key(|r| r.row.node);
    let after: Vec<ManualEditorRow> = after
        .into_iter()
        .enumerate()
        .map(|(index, r)| ManualEditorRow {
            row: TimeSlotRow {
                node: standard.len() as i32 + index as i32 + 1,
                ..r.row
            },
            ..r
        })
        .collect();
    let (established, unfinished): (Vec<ManualEditorRow>, Vec<ManualEditorRow>) = standard
        .into_iter()
        .partition(|r| !r.pending_manual_insertion);
    let mut result = before;
    result.extend(established);
    result.extend(after);
    result.extend(unfinished);
    result
}

/// removeAndRenumber(:484-485): 删除某 node 后重排标准节次 1..N,
/// 保留 Before 身份并顺延 After 节次。
pub fn remove_and_renumber(rows: &[ManualEditorRow], node: i32) -> Vec<ManualEditorRow> {
    let kept: Vec<ManualEditorRow> = rows
        .iter()
        .filter(|r| r.row.node != node)
        .cloned()
        .collect();
    renumber_manual_rows(&kept)
}

/// appendEmptyRow(:611-617): 追加标准空行(时间留空, pending=true),
/// 后置边缘随标准上界顺延; 新空卡移到视觉尾部(即使有边缘行)。
pub fn append_empty_row(rows: &[ManualEditorRow]) -> Vec<ManualEditorRow> {
    let next_node = rows.iter().filter(|r| r.row.edge_class.is_none()).count() as i32 + 1;
    let mut extended = rows.to_vec();
    extended.push(ManualEditorRow {
        row: TimeSlotRow {
            node: next_node,
            start: String::new(),
            end: String::new(),
            edge_class: None,
        },
        pending_manual_insertion: true,
    });
    let numbered = renumber_manual_rows(&extended);
    // single { edgeClass == null && node == nextNode }: 恰一行, 否则安卓抛异常。
    let added_index = numbered
        .iter()
        .position(|r| r.row.edge_class.is_none() && r.row.node == next_node)
        .expect("appendEmptyRow: renumbered rows must contain the new standard node");
    let added = numbered[added_index].clone();
    let mut result: Vec<ManualEditorRow> = numbered
        .into_iter()
        .enumerate()
        .filter(|(i, _)| *i != added_index)
        .map(|(_, r)| r)
        .collect();
    result.push(added);
    result
}

/// completeManualStart(:632-636): 双钟面有效且 end>start 才给 start。
fn complete_manual_start(row: &TimeSlotRow) -> Option<NaiveTime> {
    let first = parse_period_clock(&row.start)?;
    let last = parse_period_clock(&row.end)?;
    (last > first).then_some(first)
}

/// updateManualRowTime(:643-668): pending 卡双钟面有效且 end>start 才完成
/// (置 pending=false 并按钟面插入既有确立卡序列, 相等 start 既有在前);
/// 部分/回绕输入留原位且存储 flag 不变; 已确立卡改时间保 node 保 flag。
/// start/end=None 表示不改该字段(Kotlin 默认参数)。
pub fn update_manual_row_time(
    rows: &[ManualEditorRow],
    node: i32,
    start: Option<&str>,
    end: Option<&str>,
) -> Vec<ManualEditorRow> {
    let Some(previous) = rows.iter().find(|r| r.row.node == node) else {
        return rows.to_vec();
    };
    let updated_row = TimeSlotRow {
        start: start.unwrap_or(&previous.row.start).to_string(),
        end: end.unwrap_or(&previous.row.end).to_string(),
        ..previous.row.clone()
    };
    let completed_start = if previous.row.edge_class.is_none() && previous.pending_manual_insertion
    {
        complete_manual_start(&updated_row)
    } else {
        None
    };
    // 完成失败/部分输入: 保持原存储 flag(回绕 pending 卡仍 true,
    // 已确立卡非法钟面仍 false); 完成成功: 显式置 false(:664)。
    let updated = ManualEditorRow {
        row: updated_row,
        pending_manual_insertion: if completed_start.is_some() {
            false
        } else {
            previous.pending_manual_insertion
        },
    };
    let edited: Vec<ManualEditorRow> = rows
        .iter()
        .map(|r| {
            if r.row.node == node {
                updated.clone()
            } else {
                r.clone()
            }
        })
        .collect();
    let Some(completed_start) = completed_start else {
        return edited;
    };

    let (established, unfinished): (Vec<ManualEditorRow>, Vec<ManualEditorRow>) = edited
        .iter()
        .filter(|r| r.row.edge_class.is_none() && r.row.node != node)
        .cloned()
        .partition(|r| !r.pending_manual_insertion);
    // 只插新完成卡; 既有卡可能钟面非法, 相等 start 保持既有在前。
    let insertion_index = established
        .iter()
        .position(|r| parse_period_clock(&r.row.start).is_some_and(|s| s > completed_start))
        .unwrap_or(established.len());
    let mut ordered = established;
    ordered.insert(insertion_index, updated);
    ordered.extend(unfinished);
    let mut with_edges: Vec<ManualEditorRow> = edited
        .iter()
        .filter(|r| r.row.edge_class.is_some())
        .cloned()
        .collect();
    with_edges.extend(ordered);
    renumber_manual_rows(&with_edges)
}

/// effectiveRowsForConfirm(:870-880): 确认流唯一真源。绑既有表(id>0 且在
/// 列表中) → 该表 timeJson 解析行; None/-1/找不到 → 手动行原样穿透。
pub fn effective_rows_for_confirm(
    manual_rows: &[TimeSlotRow],
    bind_id: Option<i64>,
    tables: &[(i64, String)],
) -> Vec<TimeSlotRow> {
    let Some(id) = bind_id else {
        return manual_rows.to_vec();
    };
    if id <= 0 {
        return manual_rows.to_vec();
    }
    let Some(json) = tables.iter().find(|(tid, _)| *tid == id).map(|(_, j)| j) else {
        return manual_rows.to_vec();
    };
    parse_time_slot_rows(json)
}
