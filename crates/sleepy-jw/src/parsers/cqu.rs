//! JwCquParser.kt(127 行, b356e2349)直译: 重庆大学 my.cqu.edu.cn 课表 JSON。
//! source 非 HTML, 是 my-table-detail API 的 JSON 响应
//! {"classTimetableVOList":[{…}]}。weekRuns 位图压缩与金智 SKZC 同一套
//! 规则(基线注释明示), 复用 chaoxing::week_runs 单点(wisedu 先例)。
//! confidence: classTimetableVOList=90 / my-table-detail=80 / 其余 0。

use serde_json::{Map, Value};

use crate::course::Course;

use super::common as c;

/// JsonPrimitive.contentOrNull: 字符串/数字/布尔取内容, null/容器 → None。
fn content(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// str(k)(:44-45): contentOrNull trim, 缺位/非 primitive 空串。
fn str_of(map: &Map<String, Value>, key: &str) -> String {
    content(map.get(key))
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// int(k)(:46) = str(k).toIntOrNull()。
fn int_of(map: &Map<String, Value>, key: &str) -> Option<i32> {
    c::to_int(&str_of(map, key))
}

/// Kotlin substringBefore/After(delimiter): 找不到返回原串(前)/原串(后)。
fn before<'a>(s: &'a str, d: char) -> &'a str {
    s.split_once(d).map(|(a, _)| a).unwrap_or(s)
}

fn after<'a>(s: &'a str, d: char) -> &'a str {
    s.split_once(d).map(|(_, b)| b).unwrap_or(s)
}

/// weekRuns(:88-114): teachingWeek bitmap → 周次列表 → 连续段压缩。
/// 单段 type=0; 整体 step=2 → 首周奇=1 单周/偶=2 双周; 否则拆段 type=0。
pub fn week_runs(bitmap: &str) -> Vec<(i32, i32, i32)> {
    let weeks: Vec<i32> = bitmap
        .chars()
        .enumerate()
        .filter(|(_, ch)| *ch == '1')
        .map(|(i, _)| i as i32 + 1)
        .collect();
    super::chaoxing::week_runs(&weeks)
}

/// generateCourseList(:36-82)。
pub fn generate(source: &str) -> Vec<Course> {
    let rows: Vec<Value> = match serde_json::from_str::<Value>(source) {
        Ok(Value::Object(root)) => match root.get("classTimetableVOList") {
            Some(Value::Array(rows)) => rows.clone(),
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    for el in &rows {
        let Some(o) = el.as_object() else { continue };
        let name = str_of(o, "courseName");
        if c::is_blank(&name) {
            continue;
        }
        // instructorName "张三-数学与统计学院-教授" → "张三"(首个 '-' 前段)。
        let teacher_raw = str_of(o, "instructorName");
        let teacher = if c::is_blank(&teacher_raw) {
            String::new()
        } else {
            c::trim(before(&teacher_raw, '-')).to_string()
        };
        // position 优先, 空白回退 roomName(:56)。
        let position = str_of(o, "position");
        let room = if c::is_blank(&position) {
            str_of(o, "roomName")
        } else {
            position
        };

        let Some(day) = int_of(o, "weekDay") else {
            continue;
        };

        // periodFormat "3-4" / "5"; 前段非数字整行丢弃, 尾段非数字回退 startNode。
        let pf = str_of(o, "periodFormat");
        let (start_node, end_node) = if pf.contains('-') {
            let Some(sn) = c::to_int(c::trim(before(&pf, '-'))) else {
                continue;
            };
            let en = c::to_int(c::trim(after(&pf, '-'))).unwrap_or(sn);
            (sn, en)
        } else {
            let Some(sn) = c::to_int(c::trim(&pf)) else {
                continue;
            };
            (sn, sn)
        };

        for (sw, ew, ty) in week_runs(&str_of(o, "teachingWeek")) {
            let mut course = Course::new(
                &name,
                &room,
                &teacher,
                day.clamp(1, 7),
                start_node.max(1),
                end_node.max(start_node),
                sw,
                ew,
            );
            course.course_type = ty;
            result.push(course);
        }
    }
    result
}

/// confidence(:117-121): classTimetableVOList=90, my-table-detail=80, 其余 0。
pub fn confidence(source: &str) -> i32 {
    if source.contains("classTimetableVOList") {
        90
    } else if source.contains("my-table-detail") {
        80
    } else {
        0
    }
}

/// matchedFeatures(:123-126): 两 marker 独立命中独立追加。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("classTimetableVOList") {
        out.push("classTimetableVOList.rows".to_string());
    }
    if source.contains("my-table-detail") {
        out.push("my-table-detail".to_string());
    }
    out
}
