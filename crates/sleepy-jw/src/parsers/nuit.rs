//! JwNuitParser.kt(67 行, b356e2349)直译: datas[] 数组 courseName +
//! classDateAndPlace 串。appointments 先找完整四字段前缀再考虑教室内逗号;
//! parseDetail matchEntire; parseWeeks 剥 [..] 段 → schoolWeekRanges →
//! parity 过滤逐周展开。

use serde_json::{Map, Value};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::school_week_ranges;

use super::common as c;

fn content(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

fn string_of(map: &Map<String, Value>, key: &str) -> String {
    content(map.get(key))
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// appointments: 每个完整四字段前缀命中, 段 = 本命中起点到下一命中起点(或串尾),
/// trimStart(',', '，') 再 trim。
fn appointments(details: &str) -> Vec<String> {
    let re = c::java_regex(
        r"(?:^|[,，])\s*([0-9][^/]*?)/\s*星期[一二三四五六日]\s*/\s*第\d+节-第\d+节\s*/\s*[^/]+?\[主讲]\s*/",
    );
    let starts: Vec<usize> = re.find_iter(details).flatten().map(|m| m.start()).collect();
    starts
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = starts.get(i + 1).copied().unwrap_or(details.len());
            c::trim(details[start..end].trim_start_matches([',', '，'])).to_string()
        })
        .collect()
}

fn parse_weeks(text: &str) -> Vec<i32> {
    let stripped = c::java_regex(r"\[[^]]*]").replace_all(text, "");
    school_week_ranges(&stripped, false)
        .into_iter()
        .flat_map(|(first, last, parity)| {
            (first..=last)
                .filter(move |w| parity == 0 || w % 2 == parity % 2)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn parse_detail(name: &str, detail: &str) -> Vec<Course> {
    let Some(m) = c::match_entire(
        r"(.+?)\s*/\s*星期([一二三四五六日])\s*/\s*第(\d+)节-第(\d+)节\s*/\s*(.+?)\[主讲\]\s*/\s*(.+)",
        c::trim(detail),
    ) else {
        return Vec::new();
    };
    let weeks = parse_weeks(&m[1]);
    let day = match m[2].as_str() {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "日" => 7,
        _ => return Vec::new(),
    };
    let Some(start) = c::to_int(&m[3]) else {
        return Vec::new();
    };
    let Some(end) = c::to_int(&m[4]) else {
        return Vec::new();
    };
    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&start)
        || !(start..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&end)
    {
        return Vec::new();
    }
    let teacher = c::trim(&m[5]);
    let room = c::trim(&m[6]);
    weeks
        .into_iter()
        .map(|week| Course::new(name, room, teacher, day, start, end, week, week))
        .collect()
}

pub fn generate(source: &str) -> Vec<Course> {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(source) else {
        return Vec::new();
    };
    let Some(Value::Array(rows)) = root.get("datas") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for element in rows {
        let Some(o) = element.as_object() else {
            continue;
        };
        let name = string_of(o, "courseName");
        let details = string_of(o, "classDateAndPlace");
        if c::is_blank(&name) || c::is_blank(&details) {
            continue;
        }
        for appointment in appointments(&details) {
            out.extend(parse_detail(&name, &appointment));
        }
    }
    out
}

pub fn confidence(source: &str) -> i32 {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(source) else {
        return 0;
    };
    if matches!(root.get("datas"), Some(Value::Array(_))) && source.contains("classDateAndPlace") {
        90
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("student/courses.do") {
        out.push("student/courses.do".to_string());
    }
    if source.contains("classDateAndPlace") {
        out.push("classDateAndPlace".to_string());
    }
    if source.contains("courseName") {
        out.push("courseName".to_string());
    }
    out
}
