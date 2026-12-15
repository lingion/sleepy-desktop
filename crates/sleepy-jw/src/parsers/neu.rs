//! JwNeuParser.kt(273 行, b356e2349)直译: 东北大学强智 mobile JSON 课表。
//! datas.arrangedList[]; 普通课 cellDetail(教师[周次]对+非周次行教室)优先,
//! titleDetail[1..](首字符 Java digit)"周串 教室"次之(尾缀校区→待定),
//! weeksAndTeachers "/" 首段周串兜底, placeName 全空→1-16周整学期;
//! [实] 实验课: titleDetail[1] 第二空白段教师, placeName 首段教室(")"尾→暂未安排);
//! extractParity 单/双提取+ASCII/全角括号剥净; parseWeeks 逗号顿号分段;
//! adjustedRange 单周奇数化/双周偶数化。confidence arrangedList 锚 90。

use serde_json::Value;

use crate::course::Course;
use crate::parity::adjusted_range;
use crate::script::grammar;

use super::common as c;

/// JsonPrimitive.contentOrNull trim orEmpty(容器/null → "")。
fn content(v: &Value) -> Option<String> {
    match v {
        Value::Null | Value::Array(_) | Value::Object(_) => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
    }
}

fn str_of(map: &serde_json::Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(content)
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

/// Kotlin Char.isDigit(): BMP Nd。
fn is_java_digit(ch: char) -> bool {
    (ch as u32) <= 0xFFFF && grammar::char_is_java_digit(ch as u32 as u16)
}

/// substringBefore(String): 找不到返回原串。
fn substring_before<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// extractTeacher(:100-106): "/" 末段剥 [主讲]。
fn extract_teacher(s: &str) -> String {
    if c::is_blank(s) {
        return String::new();
    }
    let parts: Vec<&str> = s.split('/').map(|it| c::trim(it)).collect();
    let last = parts.last().copied().unwrap_or("");
    c::trim(&last.replace("[主讲]", "").replace("[主讲 ", "")).to_string()
}

/// cellDetail 教师[周次] 模式(:141)。
fn teacher_week_re() -> &'static fancy_regex::Regex {
    c::java_regex(r"([^\[\]]+)\[(\d[^\]]*?周?)\]")
}

/// extractCellDetailPairs(:135-165): 第一趟全部周次对, 第二趟首条非周次行教室。
/// placeName 形参基线未消费(签名保留)。
fn extract_cell_detail_pairs(
    cell_detail: Option<&Vec<Value>>,
    _place_name: &str,
) -> Vec<(String, String)> {
    let Some(items) = cell_detail else {
        return Vec::new();
    };
    if items.is_empty() {
        return Vec::new();
    }
    let re = teacher_week_re();
    let texts: Vec<String> = items
        .iter()
        .filter_map(Value::as_object)
        .map(|o| str_of(o, "text"))
        .filter(|it| !it.is_empty())
        .collect();
    let mut out: Vec<(String, String)> = Vec::new();
    for text in &texts {
        for m in re.captures_iter(text).filter_map(|m| m.ok()) {
            let weeks = c::trim(&m[2]).to_string();
            if weeks.chars().any(is_java_digit) {
                out.push((weeks, String::new()));
            }
        }
    }
    if out.is_empty() {
        return Vec::new();
    }
    let room = texts
        .iter()
        .find(|it| !re.is_match(it).unwrap_or(false))
        .cloned()
        .unwrap_or_default();
    out.into_iter()
        .map(|(weeks, _)| (weeks, room.clone()))
        .collect()
}

/// extractWeeksAndRooms(:113-133)。
fn extract_weeks_and_rooms(
    title_detail: Option<&Vec<Value>>,
    weeks_and_teachers: &str,
    cell_detail: Option<&Vec<Value>>,
    place_name: &str,
) -> Vec<(String, String)> {
    let by_cell = extract_cell_detail_pairs(cell_detail, place_name);
    if !by_cell.is_empty() {
        return by_cell;
    }
    let mut details: Vec<(String, String)> = Vec::new();
    if let Some(title) = title_detail {
        for el in title.iter().skip(1) {
            let s = content(el)
                .map(|v| c::trim(&v).to_string())
                .unwrap_or_default();
            if s.is_empty() || !s.chars().next().map(is_java_digit).unwrap_or(false) {
                continue;
            }
            let parts: Vec<&str> = s.split(' ').filter(|it| !it.is_empty()).collect();
            if parts.len() >= 2 {
                let weeks = c::trim(parts[0]).to_string();
                let raw_room = c::trim(parts[parts.len() - 1]);
                let room = if raw_room.ends_with("校区") {
                    "待定".to_string()
                } else {
                    raw_room.to_string()
                };
                details.push((weeks, room));
            } else {
                details.push((c::trim(parts[0]).to_string(), String::new()));
            }
        }
    }
    if !details.is_empty() {
        return details;
    }
    let fallback_weeks = weeks_and_teachers
        .split('/')
        .next()
        .map(|it| c::trim(it))
        .unwrap_or("");
    if !fallback_weeks.is_empty() {
        return vec![(fallback_weeks.to_string(), String::new())];
    }
    if !c::is_blank(place_name) {
        vec![("1-16周".to_string(), place_name.to_string())]
    } else {
        Vec::new()
    }
}

/// extractTeacherFromCellDetail(:171-181)。
fn extract_teacher_from_cell_detail(cell_detail: Option<&Vec<Value>>) -> String {
    let Some(items) = cell_detail else {
        return String::new();
    };
    if items.is_empty() {
        return String::new();
    }
    let re = teacher_week_re();
    for el in items {
        let Some(obj) = el.as_object() else { continue };
        let text = str_of(obj, "text");
        if let Some(m) = re.captures(&text).ok().flatten() {
            return c::trim(&m[1]).to_string();
        }
    }
    String::new()
}

/// extractLabTeacher(:184-188): titleDetail[1] 第二空白段(split 保留空段)。
fn extract_lab_teacher(title_detail: Option<&Vec<Value>>) -> String {
    let detail = title_detail
        .and_then(|t| t.get(1))
        .and_then(content)
        .map(|v| c::trim(&v).to_string())
        .unwrap_or_default();
    let ws = c::java_regex(r"\s+");
    ws.split(&detail)
        .filter_map(|it| it.ok())
        .nth(1)
        .unwrap_or("")
        .to_string()
}

/// extractLabWeeksAndRoom(:191-200)。
fn extract_lab_weeks_and_room(
    map: &serde_json::Map<String, Value>,
    weeks_and_teachers: &str,
) -> (String, String) {
    let raw_place = str_of(map, "placeName");
    let ws = c::java_regex(r"\s+");
    let place = ws
        .split(&raw_place)
        .filter_map(|it| it.ok())
        .next()
        .unwrap_or("");
    let room = if place.ends_with(')') {
        "暂未安排教室".to_string()
    } else {
        place.to_string()
    };
    let weeks = c::trim(substring_before(weeks_and_teachers, "[")).to_string();
    (weeks, room)
}

/// extractParity(:207-215)。
fn extract_parity(s: &str) -> (i32, String) {
    let parity = if s.contains('单') {
        1
    } else if s.contains('双') {
        2
    } else {
        0
    };
    let clean = s
        .replace('（', "(")
        .replace('）', ")")
        .replace("(单)", "")
        .replace("(双)", "");
    (parity, clean)
}

/// parseWeeks(:221-239): "1-16周"/"2,4,6,8"; b 解析失败回退 a(基线 ?: a)。
fn parse_weeks(s: &str) -> Vec<(i32, i32)> {
    if c::is_blank(s) {
        return Vec::new();
    }
    let clean = c::trim(
        &s.replace('周', "")
            .replace("单周", "")
            .replace("双周", "")
            .replace('单', "")
            .replace('双', ""),
    )
    .to_string();
    if c::is_blank(&clean) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for seg in c::split_chars(&clean, &[',', '，', '、']) {
        let seg = c::trim(&seg);
        if seg.is_empty() {
            continue;
        }
        if seg.contains('-') {
            let split = c::split_limit2(seg, '-');
            let parts: Vec<&str> = split.iter().map(|p| c::trim(p.as_str())).collect();
            let Some(a) = parts.first().and_then(|p| c::to_int(p)) else {
                continue;
            };
            let b = parts.get(1).and_then(|p| c::to_int(p)).unwrap_or(a);
            out.push((a, b));
        } else if let Some(v) = c::to_int(seg) {
            out.push((v, v));
        }
    }
    out
}

/// generateCourseList(:37-92)。
pub fn generate(source: &str) -> Vec<Course> {
    let Ok(root) = serde_json::from_str::<Value>(source) else {
        return Vec::new();
    };
    let Some(root) = root.as_object() else {
        return Vec::new();
    };
    let Some(datas) = root.get("datas").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(arranged) = datas.get("arrangedList").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for el in arranged {
        let Some(obj) = el.as_object() else { continue };
        let name = str_of(obj, "courseName");
        if name.is_empty() {
            continue;
        }
        let Some(day) = c::to_int(&str_of(obj, "dayOfWeek")) else {
            continue;
        };
        let Some(begin) = c::to_int(&str_of(obj, "beginSection")) else {
            continue;
        };
        let end = c::to_int(&str_of(obj, "endSection")).unwrap_or(begin);
        let weeks_and_teachers = str_of(obj, "weeksAndTeachers");
        let title_detail = obj.get("titleDetail").and_then(Value::as_array);
        let cell_detail = obj.get("cellDetail").and_then(Value::as_array);
        let place_name = str_of(obj, "placeName");
        let is_lab = name.starts_with("[实]");
        let entries = if is_lab {
            vec![extract_lab_weeks_and_room(obj, &weeks_and_teachers)]
        } else {
            extract_weeks_and_rooms(title_detail, &weeks_and_teachers, cell_detail, &place_name)
        };
        let teacher = if is_lab {
            extract_lab_teacher(title_detail)
        } else {
            let from_cell = extract_teacher_from_cell_detail(cell_detail);
            if !from_cell.is_empty() {
                from_cell
            } else {
                extract_teacher(&weeks_and_teachers)
            }
        };
        for (weeks_str, room) in entries {
            if weeks_str.is_empty() {
                continue;
            }
            let (parity, cleaned_weeks) = extract_parity(&weeks_str);
            for (sw, ew) in parse_weeks(&cleaned_weeks) {
                let (adjusted_start, adjusted_end) = adjusted_range(sw, ew, parity);
                let mut course = Course::new(
                    &name,
                    &room,
                    &teacher,
                    day,
                    begin,
                    end,
                    adjusted_start,
                    adjusted_end,
                );
                course.course_type = parity;
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:241-249)。
pub fn confidence(source: &str) -> i32 {
    if c::is_blank(source) {
        return 0;
    }
    let Ok(root) = serde_json::from_str::<Value>(source) else {
        return 0;
    };
    let Some(root) = root.as_object() else {
        return 0;
    };
    let has_anchor = root
        .get("datas")
        .and_then(Value::as_object)
        .and_then(|d| d.get("arrangedList"))
        .map(Value::is_array)
        .unwrap_or(false);
    if has_anchor {
        90
    } else {
        0
    }
}

/// matchedFeatures(:251-261)。
pub fn matched_features(source: &str) -> Vec<String> {
    let ok = serde_json::from_str::<Value>(source)
        .ok()
        .and_then(|root| root.as_object().cloned())
        .and_then(|root| root.get("datas").and_then(Value::as_object).cloned())
        .and_then(|datas| datas.get("arrangedList").map(Value::is_array))
        .unwrap_or(false);
    if ok {
        vec!["arrangedList".to_string()]
    } else {
        Vec::new()
    }
}
