//! JwKustParser.kt(63 行, b356e2349)直译: KMUST 统一门户周课表网格,
//! rowIndex-1 即节次(前两行是表头), 列号即星期(1..7);
//! 同键课程紧邻节次就地延长 endNode(rowspan 去重), 隔空节另起一课。
//! explicitScheduleEnd 资源界消费 bounds 单点。

use serde_json::Value;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;

/// kotlinx JsonPrimitive.contentOrNull: 字符串/数字/布尔内容文本, null/容器 None。
fn primitive_content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// JsonObject.string(:62-63)。
fn string(map: &serde_json::Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(primitive_content)
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// kotlinx Json { isLenient } total 化入口(qz_app 同款记档):
/// serde_json 合法子集同语义, 失败空。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(source).ok()
}

/// generateCourseList(:15-48)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(data) = root.get("data").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(grid) = data.get("resultsJsonArr").and_then(Value::as_array) else {
        return Vec::new();
    };
    let Some(week) = c::to_int(&string(data, "zs")) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    // lastByKey: 键=copy(startNode=0,endNode=0) 的 JwCourse 等值; 保序查找。
    let mut last_by_key: Vec<(Course, usize)> = Vec::new();
    for (row_index, row_element) in grid.iter().enumerate() {
        let Some(row) = row_element.as_array() else {
            continue;
        };
        let row_index = row_index as i32;
        if row_index < 2 || row_index - 1 > EXPLICIT_SCHEDULE_RESOURCE_BOUND {
            continue;
        }
        let section = row_index - 1;
        for (column_index, cell_element) in row.iter().enumerate() {
            let day = column_index as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            let cell = primitive_content(cell_element)
                .map(|s| c::trim(&s).to_string())
                .unwrap_or_default();
            if c::is_blank(&cell) {
                continue;
            }
            let fields: Vec<&str> = cell
                .splitn(2, ';')
                .next()
                .unwrap_or("")
                .split(',')
                .collect();
            let name = c::trim(fields.first().copied().unwrap_or("")).to_string();
            if c::is_blank(&name) {
                continue;
            }
            let room = c::trim(fields.get(1).copied().unwrap_or("")).to_string();
            let teacher = c::trim(cell.splitn(2, ';').nth(1).unwrap_or("")).to_string();
            let key = Course::new(&name, &room, &teacher, day, 0, 0, week, week);
            let previous_index = last_by_key
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, idx)| *idx);
            let extend = previous_index
                .map(|idx| out[idx].end_node + 1 == section)
                .unwrap_or(false);
            if extend {
                out[previous_index.unwrap()].end_node = section;
            } else {
                match last_by_key.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, idx)) => *idx = out.len(),
                    None => last_by_key.push((key, out.len())),
                }
                out.push(Course::new(
                    &name, &room, &teacher, day, section, section, week, week,
                ));
            }
        }
    }
    out
}

/// confidence(:50-53): data.resultsJsonArr 为数组 90, 否则 0。
pub fn confidence(source: &str) -> i32 {
    parse_root(source)
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|root| root.get("data"))
        .and_then(Value::as_object)
        .map(|data| {
            if data
                .get("resultsJsonArr")
                .map(Value::is_array)
                .unwrap_or(false)
            {
                90
            } else {
                0
            }
        })
        .unwrap_or(0)
}

/// matchedFeatures(:55-59): 三文本锚顺序 queryAWeekSchedule/resultsJsonArr/weekcount。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("queryAWeekSchedule") {
        out.push("queryAWeekSchedule".to_string());
    }
    if source.contains("resultsJsonArr") {
        out.push("resultsJsonArr".to_string());
    }
    if source.contains("weekcount") {
        out.push("weekcount".to_string());
    }
    out
}
