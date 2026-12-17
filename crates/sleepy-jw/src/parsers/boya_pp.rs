//! JwBoyaPpParser.kt(209 行, b356e2349)直译: 博雅研究生平台 JSON 课表。
//! 三形态 extractRows(root 数组/{rows}/{data 或 data.rows});
//! suspension/deleted=="true" 剔除; intOf 原始数字/数字字符串/数组首元素;
//! 教师 distinct sorted "、"连接(非数组整体归空);
//! LinkedHashMap (课名,星期,(教室,教师)) → 节号 → 周次集合,
//! 节号连续且周次集合相等合并; weekRuns 单段0/恒差2单双/多段0。

use indexmap::IndexMap;
use serde_json::Value;

use crate::course::Course;

use super::common as c;

/// JsonPrimitive.contentOrNull: null 容器 None, 原始类型文本。
fn content(v: &Value) -> Option<String> {
    match v {
        Value::Null | Value::Array(_) | Value::Object(_) => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
    }
}

/// str(:73-74): contentOrNull trim orEmpty。
fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(content)
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// intOf(:77-90): intOrNull=content.toIntOrNull(不 trim),
/// 原始类型再试 trim; 数组首元素只走 intOrNull(不 trim 不二次)。
fn int_of(map: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<i32> {
    for key in keys {
        let Some(el) = map.get(*key) else { continue };
        let n = match el {
            Value::Array(items) => items.first().and_then(content).and_then(|s| c::to_int(&s)),
            other => content(other).and_then(|s| c::to_int(&s).or_else(|| c::to_int(c::trim(&s)))),
        };
        if n.is_some() {
            return n;
        }
    }
    None
}

/// confidence(:60-61)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"rows\"") && source.contains("\"courseName\"") {
        90
    } else {
        0
    }
}

/// matchedFeatures(:63-70)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if source.contains("\"rows\"") {
        hits.push("boya_pp:rows".to_string());
    }
    if source.contains("\"courseName\"") {
        hits.push("boya_pp:courseName".to_string());
    }
    if source.contains("\"whichWeek\"") {
        hits.push("boya_pp:whichWeek".to_string());
    }
    if source.contains("\"lessonNumber\"") {
        hits.push("boya_pp:lessonNumber".to_string());
    }
    hits
}

/// extractRows(:172-187): kotlinx isLenient total 化 = serde_json 合法子集失败空。
fn extract_rows(source: &str) -> Option<Vec<Value>> {
    let root: Value = serde_json::from_str(source).ok()?;
    match &root {
        Value::Array(items) => Some(items.clone()),
        Value::Object(map) => match map.get("rows") {
            Some(Value::Array(items)) => Some(items.clone()),
            _ => match map.get("data") {
                Some(Value::Array(items)) => Some(items.clone()),
                Some(Value::Object(data)) => data.get("rows").and_then(Value::as_array).cloned(),
                _ => None,
            },
        },
        _ => None,
    }
}

/// weekRuns(:190-208)。
fn week_runs(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    if weeks.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<(i32, i32)> = Vec::new();
    let mut start = weeks[0];
    let mut prev = weeks[0];
    for &w in &weeks[1..] {
        if w == prev + 1 {
            prev = w;
        } else {
            runs.push((start, prev));
            start = w;
            prev = w;
        }
    }
    runs.push((start, prev));
    if runs.len() == 1 {
        return vec![(runs[0].0, runs[0].1, 0)];
    }
    if weeks.len() >= 2 && weeks.windows(2).all(|w| w[1] - w[0] == 2) {
        let ty = if weeks[0] % 2 == 1 { 1 } else { 2 };
        return vec![(weeks[0], *weeks.last().unwrap(), ty)];
    }
    runs.into_iter().map(|(a, b)| (a, b, 0)).collect()
}

/// generate 分组用的键 (name, day, room, teacher)。
type GroupKey = (String, i32, String, String);

/// generateCourseList(:92-169)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(rows) = extract_rows(source) else {
        return Vec::new();
    };
    // (name, day, room, teacher) → node → 周次集合(LinkedHashMap 保序)。
    let mut grouped: IndexMap<GroupKey, IndexMap<i32, std::collections::BTreeSet<i32>>> =
        IndexMap::new();
    for el in &rows {
        let Some(o) = el.as_object() else { continue };
        if o.get("suspension").and_then(content).as_deref() == Some("true") {
            continue;
        }
        if o.get("deleted").and_then(content).as_deref() == Some("true") {
            continue;
        }
        let name = str_of(o, "courseName");
        if c::is_blank(&name) {
            continue;
        }
        let Some(day) = int_of(o, &["week"]) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        let Some(node) = int_of(o, &["lessonNumber"]) else {
            continue;
        };
        if node < 1 {
            continue;
        }
        let Some(week) = int_of(o, &["whichWeek", "originWhichWeek"]) else {
            continue;
        };
        let room = {
            let primary = str_of(o, "classroomName");
            if c::is_blank(&primary) {
                str_of(o, "classroomCode")
            } else {
                primary
            }
        };
        // runCatching: courseTeacher 非数组整体异常 → ""。
        let teacher = match o.get("courseTeacher") {
            None | Some(Value::Null) => String::new(),
            Some(Value::Array(items)) => {
                let mut names: Vec<String> = items
                    .iter()
                    .filter_map(|t| t.as_object())
                    .filter_map(|t| t.get("name").and_then(content))
                    .map(|n| c::trim(&n).to_string())
                    .filter(|n| !c::is_blank(n))
                    .collect();
                names.sort();
                names.dedup();
                names.join("、")
            }
            Some(_) => String::new(),
        };
        grouped
            .entry((name, day, room, teacher))
            .or_default()
            .entry(node)
            .or_default()
            .insert(week);
    }
    let mut result: Vec<Course> = Vec::new();
    for ((name, day, room, teacher), node_weeks) in &grouped {
        let mut nodes: Vec<i32> = node_weeks.keys().copied().collect();
        nodes.sort();
        let mut i = 0usize;
        while i < nodes.len() {
            let mut j = i;
            while j + 1 < nodes.len()
                && nodes[j + 1] == nodes[j] + 1
                && node_weeks[&nodes[j + 1]] == node_weeks[&nodes[j]]
            {
                j += 1;
            }
            let start_node = nodes[i];
            let end_node = nodes[j];
            let weeks: Vec<i32> = node_weeks[&nodes[i]].iter().copied().collect();
            for (sw, ew, ty) in week_runs(&weeks) {
                let mut course =
                    Course::new(name, room, teacher, *day, start_node, end_node, sw, ew);
                course.course_type = ty;
                result.push(course);
            }
            i = j + 1;
        }
    }
    result
}
