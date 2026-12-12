//! 课表节点时间表的共享纯逻辑(core-1 最小切片)。
//! 证据: TimeTableUtils.kt(TimeTableUtils.kt:53-66 DEFAULT_TIME_JSON、
//! parseNodes、timeToNode)。core-5 将在此扩展水合/combo/remap 全量。

use chrono::NaiveTime;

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

/// Kotlin String.toIntOrNull 语义: 可选 +/- 前缀 + 纯 ASCII 数字, 溢出返回 None, 不 trim。
fn kotlin_to_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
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