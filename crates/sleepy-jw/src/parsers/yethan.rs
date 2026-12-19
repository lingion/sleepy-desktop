//! JwYethanParser.kt(173 行, b356e2349)直译: 西南交大 yhxt 以专平台课表 JSON。
//! classTime 顿号枚举正解文法(枚举只作用于周次列表, 整串共享一个
//! 「星期X 节」后缀); classPlace 四形态括号判别; weekRuns 周上限 30
//! (基线原样, 非资源界 366); 槽位后缀 [1-9] 开头(无 classTime0)。
//! 失效码 A0422/A0230 → 空列表但 confidence 60。

use serde_json::Value;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;

/// 顿号枚举正解文法(:51)。
const CLASS_TIME_PATTERN: &str = r"^([0-9、\-]+)周\s*星期(.)\s*([0-9\-]+)节$";

/// kotlinx Json { isLenient } total 化入口(qz_app 同款记档)。
fn parse_root(source: &str) -> Option<Value> {
    serde_json::from_str(source).ok()
}

/// JsonPrimitive.contentOrNull trim orEmpty(:66-67)。
fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    let content = match map.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    };
    content.map(|s| c::trim(&s).to_string()).unwrap_or_default()
}

/// weekRuns(:113-128): 顿号切列表项, 项内 '-' 区间; 周界 1..30(基线原样)。
pub fn week_runs(week_list: &str) -> Vec<(i32, i32)> {
    let mut runs = Vec::new();
    for part in week_list.split('、') {
        let p = c::trim(part);
        if p.is_empty() {
            continue;
        }
        if p.contains('-') {
            let Some(s) = c::to_int(c::trim(p.split('-').next().unwrap_or(""))) else {
                continue;
            };
            let Some(e) = c::to_int(c::trim(p.split_once('-').map(|x| x.1).unwrap_or(""))) else {
                continue;
            };
            if (1..=30).contains(&s) && (s..=30).contains(&e) {
                runs.push((s, e));
            }
        } else if let Some(w) = c::to_int(p) {
            if (1..=30).contains(&w) {
                runs.push((w, w));
            }
        }
    }
    runs
}

/// roomOf(:135-154): 双括号截教师/Online 特例/编码教室拉丁单括号截教师/
/// 中文单括号按校区原样保留。
fn room_of(place: &str) -> String {
    let p = c::trim(place);
    if p.is_empty() {
        return String::new();
    }
    let open_count = p.chars().filter(|ch| *ch == '(' || *ch == '（').count();
    if open_count >= 2 {
        let last_open = match p.rfind('(') {
            Some(i) => i,
            None => match p.rfind('（') {
                Some(i) => i,
                None => usize::MAX,
            },
        };
        // lastIndexOf < 0 对位: 两种开括号都缺席时不截(open_count>=2 时不可达)。
        if last_open != usize::MAX && last_open > 0 {
            return c::trim(&p[..last_open]).to_string();
        }
    }
    let lower = p.to_lowercase();
    if lower.starts_with("online") {
        return "Online".to_string();
    }
    if let Some(m) = c::match_entire(r"^([A-Za-z0-9]+)\s*\(([^()]+)\)$", p) {
        if m[2].chars().all(|ch| !('一'..='鿿').contains(&ch)) {
            return c::trim(&m[1]).to_string();
        }
    }
    p.to_string()
}

/// dayCharToNumber(:53-56)。
fn day_of(ch: char) -> Option<i32> {
    match ch {
        '一' => Some(1),
        '二' => Some(2),
        '三' => Some(3),
        '四' => Some(4),
        '五' => Some(5),
        '六' => Some(6),
        '日' | '天' => Some(7),
        _ => None,
    }
}

/// generateCourseList(:58-107)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(rows) = root.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut result: Vec<Course> = Vec::new();
    for el in rows {
        let Some(o) = el.as_object() else { continue };
        let name = str_of(o, "courseName");
        if c::is_blank(&name) {
            continue;
        }
        let teacher = str_of(o, "staffName");
        let mut slots: Vec<i32> = o
            .keys()
            .filter_map(|k| c::match_entire(r"classTime([1-9]\d*)", k))
            .filter_map(|m| c::to_int(&m[1]))
            .collect();
        slots.sort();
        for i in slots {
            let time_raw = str_of(o, &format!("classTime{i}"));
            if c::is_blank(&time_raw) {
                continue;
            }
            let place = room_of(&str_of(o, &format!("classPlace{i}")));
            let Some(m) = c::match_entire(CLASS_TIME_PATTERN, &time_raw) else {
                continue;
            };
            let Some(day_char) = m[2].chars().next() else {
                continue;
            };
            let Some(day) = day_of(day_char) else {
                continue;
            };
            let node_str = &m[3];
            let start_node = if node_str.contains('-') {
                match c::to_int(c::trim(node_str.split('-').next().unwrap_or(""))) {
                    Some(v) => v,
                    None => continue,
                }
            } else {
                match c::to_int(c::trim(node_str)) {
                    Some(v) => v,
                    None => continue,
                }
            };
            let end_node = if node_str.contains('-') {
                match c::to_int(c::trim(node_str.split_once('-').map(|x| x.1).unwrap_or(""))) {
                    Some(v) => v,
                    None => continue,
                }
            } else {
                start_node
            };
            if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&start_node)
                || !(start_node..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&end_node)
            {
                continue;
            }
            for (sw, ew) in week_runs(&m[1]) {
                result.push(Course::new(
                    &name, &place, &teacher, day, start_node, end_node, sw, ew,
                ));
            }
        }
    }
    result
}

/// confidence(:157-164): 90/80/60 三档。
pub fn confidence(source: &str) -> i32 {
    if source.contains("student-course-schedule")
        || (source.contains("\"code\":\"00000\"") && source.contains("\"courseName\""))
    {
        90
    } else if source.contains("classTime1") || source.contains("classPlace1") {
        80
    } else if source.contains("\"code\":\"A0422\"")
        || source.contains("\"code\":\"A0230\"")
        || source.contains("yhxt")
    {
        60
    } else {
        0
    }
}

/// matchedFeatures(:166-172): 五文本锚按序。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("student-course-schedule") {
        out.push("student-course-schedule".to_string());
    }
    if source.contains("\"code\":\"00000\"") {
        out.push("code.00000".to_string());
    }
    if source.contains("classTime1") {
        out.push("classTime1..40".to_string());
    }
    if source.contains("classPlace1") {
        out.push("classPlace1..40".to_string());
    }
    if source.contains("staffName") {
        out.push("staffName".to_string());
    }
    out
}
