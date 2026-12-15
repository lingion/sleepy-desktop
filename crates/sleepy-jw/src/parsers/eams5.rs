//! JwEams5Parser.kt(415 行, b356e2349) + Eams5PathPrefix.kt(37 行)直译。
//! 三形态优先序: studentTableVms/Vm activities(print-data, distinct 去重)
//! → data.lessons(非空) → result.lessonList+scheduleList(HFUT)。
//! courseUnitList 布局查表(issue#46)不完整整行退回 inferNodes。
//! parseWeekRanges 严格 matchEntire, 任一 token 失败整体空; parity 起点抬升
//! end 不收缩。registry 键 eams5/nwpu/jmu/shuwei_new 共享本实现。

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::course::Course;
use crate::script::grammar;

use super::common as c;

/// JsonPrimitive.contentOrNull: 字符串原样, 数字/布尔走 JSON 打印, 其余 None。
fn content(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

fn text(map: &Map<String, Value>, key: &str) -> Option<String> {
    content(map.get(key))
}

fn int_of(map: &Map<String, Value>, key: &str) -> Option<i32> {
    text(map, key).and_then(|s| c::to_int(&s))
}

/// clockTime(value): 0 → ""; 否则 toString().padStart(4,'0') 前2+":"+后2。
fn clock_time(value: i32) -> String {
    if value == 0 {
        return String::new();
    }
    let raw = value.to_string();
    let padded: String = if raw.chars().count() < 4 {
        format!("{}{raw}", "0".repeat(4 - raw.chars().count()))
    } else {
        raw
    };
    let head: String = padded.chars().take(2).collect();
    let tail: String = padded.chars().skip(2).collect();
    format!("{head}:{tail}")
}

/// sectionIndex(HHmm): 五段起点 ±10 分钟吸附, 其它 None。
fn section_index(time: i32) -> Option<i32> {
    let mins = (time / 100) * 60 + time % 100;
    for (slot, sec) in [(480, 0), (610, 1), (840, 2), (970, 3), (1140, 4)] {
        if (mins - slot).abs() <= 10 {
            return Some(sec);
        }
    }
    None
}

/// inferNodes(startTime, endTime, periods) → (startNode, endNode)。
fn infer_nodes(start_time: i32, end_time: i32, periods: i32) -> Option<(i32, i32)> {
    let Some(start_sec) = section_index(start_time) else {
        if periods <= 0 {
            return None;
        }
        let end_node = (1 + periods - 1).max(1);
        return Some((1, end_node));
    };
    let start_node = start_sec * 2 + 1;
    let end_sec = section_index(end_time);
    let end_node = match end_sec {
        None => (start_node + periods - 1).max(start_node),
        Some(s) if s == start_sec => start_node + 1,
        Some(s) if s > start_sec => s * 2,
        Some(_) => start_node,
    };
    Some((start_node, end_node.max(start_node)))
}

/// parseWeekRanges(:319-336): 严格全串 token, 任一失败整体空; distinct 保序。
/// pub(crate): JwUstcParser 经 JwEams5Parser("").parseWeekRanges 单点消费。
pub(crate) fn parse_week_ranges(week_indexes: &str) -> Vec<(i32, i32, i32)> {
    let text = c::trim(week_indexes).replace('（', "(").replace('）', ")");
    if text.is_empty() {
        return Vec::new();
    }
    // Kotlin RegexOption.IGNORE_CASE(无 UNICODE_CASE): ASCII 大小写折叠。
    // 模式内可折叠字符仅 odd/even(ASCII), 单双无大小写, (?i) 同语义。
    let pattern = format!(
        r"\A(?i)(?:{})\z",
        grammar::java_s(
            r"第?([0-9]+)(?:\s*-\s*([0-9]+))?\s*(?:([单双]|odd|even)周?|周(?:\(([单双]|odd|even)周?\))?|\(([单双]|odd|even)周?\))?"
        )
    );
    let re = fancy_regex::Regex::new(&pattern).expect("eams5 week token regex");
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    for part in text.split([',', '，']) {
        let caps = match re.captures(c::trim(part)).ok().flatten() {
            Some(caps) => caps,
            None => return Vec::new(),
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let Some(first) = c::to_int(g(1)) else {
            return Vec::new();
        };
        let last_text = if g(2).is_empty() { g(1) } else { g(2) };
        let Some(last) = c::to_int(last_text) else {
            return Vec::new();
        };
        if first < 1 || last < first {
            return Vec::new();
        }
        // 基线 L329 groupValues.drop(3).firstOrNull { isNotEmpty }: 组 3 裸标记 /
        // 组 4 周(单) / 组 5 无周前缀裸括号, 三组按序取首个非空(审查 F1 补组 5)。
        let marker = [g(3), g(4), g(5)]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_lowercase();
        let parity = match marker.as_str() {
            "单" | "odd" => 1,
            "双" | "even" => 2,
            _ => 0,
        };
        let start = first as i64
            + if parity != 0 && first % 2 != parity % 2 {
                1
            } else {
                0
            };
        if start > last as i64 {
            continue;
        }
        let triple = (start as i32, last, parity);
        if !out.contains(&triple) {
            out.push(triple);
        }
    }
    out
}

pub fn generate(source: &str) -> Vec<Course> {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(source) else {
        return Vec::new();
    };

    // AHU print-data 形态优先: studentTableVms[] 数组 + studentTableVm 单对象。
    if matches!(root.get("studentTableVms"), Some(Value::Array(_)))
        || matches!(root.get("studentTableVm"), Some(Value::Object(_)))
    {
        let mut tables: Vec<&Value> = match root.get("studentTableVms") {
            Some(Value::Array(items)) => items.iter().collect(),
            _ => Vec::new(),
        };
        if let Some(single) = root.get("studentTableVm").filter(|v| v.is_object()) {
            tables.push(single);
        }
        let mut out: Vec<Course> = Vec::new();
        for table in tables {
            if let Some(Value::Array(activities)) =
                table.as_object().and_then(|o| o.get("activities"))
            {
                for course in parse_ahu_print_data_activities(activities) {
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
        return out;
    }

    let ahu_lessons = root
        .get("data")
        .and_then(Value::as_object)
        .and_then(|d| d.get("lessons"))
        .and_then(Value::as_array);
    if let Some(lessons) = ahu_lessons {
        if !lessons.is_empty() {
            return parse_ahu_lessons(lessons);
        }
    }

    // HFUT 形态: result.lessonList + result.scheduleList。
    let Some(result) = root.get("result").and_then(Value::as_object) else {
        return Vec::new();
    };

    // issue#46 布局查表: startTime→indexNo; unitEnds (endTime,indexNo) 稳定排序。
    let mut unit_by_start: HashMap<i32, i32> = HashMap::new();
    let mut unit_ends: Vec<(i32, i32)> = Vec::new();
    if let Some(Value::Array(units)) = root.get("courseUnitList") {
        for u in units {
            let Some(o) = u.as_object() else { continue };
            let (Some(idx), Some(st), Some(et)) = (
                int_of(o, "indexNo"),
                int_of(o, "startTime"),
                int_of(o, "endTime"),
            ) else {
                continue;
            };
            unit_by_start.insert(st, idx);
            unit_ends.push((et, idx));
        }
        unit_ends.sort_by_key(|p| p.0);
    }

    let mut name_map: HashMap<String, String> = HashMap::new();
    if let Some(Value::Array(lessons)) = result.get("lessonList") {
        for el in lessons {
            let Some(o) = el.as_object() else { continue };
            let id = text(o, "id").unwrap_or_default();
            let name = text(o, "courseName").unwrap_or_default();
            if !c::is_blank(&id) && !c::is_blank(&name) {
                name_map.insert(id, name);
            }
        }
    }

    let Some(Value::Array(schedules)) = result.get("scheduleList") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for el in schedules {
        let Some(o) = el.as_object() else { continue };
        let Some(lesson_id_int) = int_of(o, "lessonId") else {
            continue;
        };
        let lesson_id_str = lesson_id_int.to_string();
        let name = name_map
            .get(&lesson_id_str)
            .cloned()
            .unwrap_or(lesson_id_str);
        let room = o
            .get("room")
            .and_then(Value::as_object)
            .and_then(|r| text(r, "nameZh"))
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let teacher = text(o, "personName")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let Some(day) = int_of(o, "weekday") else {
            continue;
        };
        let Some(week_index) = int_of(o, "weekIndex") else {
            continue;
        };
        if !(1..=7).contains(&day) || week_index < 1 {
            continue;
        }
        let start_time = int_of(o, "startTime").unwrap_or(0);
        let end_time = int_of(o, "endTime").unwrap_or(0);
        let periods = int_of(o, "periods").unwrap_or(1);
        if !Course::is_valid_time_range(&clock_time(start_time), &clock_time(end_time)) {
            continue;
        }
        let inferred = if !unit_by_start.is_empty() {
            let su = unit_by_start.get(&start_time).copied();
            let eu = su.and_then(|_| {
                unit_ends
                    .iter()
                    .rev()
                    .find(|p| p.0 <= end_time)
                    .map(|p| p.1)
            });
            match (su, eu) {
                (Some(su), Some(eu)) if eu >= su => Some((su, eu)),
                _ => infer_nodes(start_time, end_time, periods),
            }
        } else {
            infer_nodes(start_time, end_time, periods)
        };
        let Some((first, second)) = inferred else {
            continue;
        };
        let mut course = Course::new(
            c::trim(&name),
            &room,
            &teacher,
            day.clamp(1, 7),
            first.max(1),
            second.max(first),
            week_index,
            week_index,
        );
        course.start_time = clock_time(start_time);
        course.end_time = clock_time(end_time);
        out.push(course);
    }
    out
}

/// data.lessons[] 扁平形态(AHU get-data)。teacher 首支不 trim(基线原样)。
fn parse_ahu_lessons(lessons: &[Value]) -> Vec<Course> {
    let mut out = Vec::new();
    for el in lessons {
        let Some(o) = el.as_object() else { continue };
        let lesson_id = text(o, "lessonId").or_else(|| text(o, "id"));
        let Some(lesson_id) = lesson_id.filter(|s| !c::is_blank(s)) else {
            continue;
        };
        let name = text(o, "courseName").unwrap_or(lesson_id);
        let room = text(o, "room")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let teacher = text(o, "teacher")
            .or_else(|| text(o, "personName").map(|s| c::trim(&s).to_string()))
            .unwrap_or_default();
        let Some(day) = int_of(o, "weekday") else {
            continue;
        };
        let Some(week_index) = int_of(o, "weekIndex") else {
            continue;
        };
        if !(1..=7).contains(&day) || week_index < 1 {
            continue;
        }
        let start_time = int_of(o, "startTime").unwrap_or(0);
        let end_time = int_of(o, "endTime").unwrap_or(0);
        let periods = int_of(o, "periods").unwrap_or(1);
        if !Course::is_valid_time_range(&clock_time(start_time), &clock_time(end_time)) {
            continue;
        }
        let Some((first, second)) = infer_nodes(start_time, end_time, periods) else {
            continue;
        };
        let mut course = Course::new(
            c::trim(&name),
            &room,
            &teacher,
            day.clamp(1, 7),
            first.max(1),
            second.max(first),
            week_index,
            week_index,
        );
        course.start_time = clock_time(start_time);
        course.end_time = clock_time(end_time);
        out.push(course);
    }
    out
}

/// studentTableVms[].activities[] print-data 形态(节次权威直给)。
fn parse_ahu_print_data_activities(activities: &[Value]) -> Vec<Course> {
    let mut out = Vec::new();
    for el in activities {
        let Some(o) = el.as_object() else { continue };
        let Some(name) = text(o, "courseName") else {
            continue;
        };

        // teacherNames → teachers → teacherList 首个在场数组; 名字过滤 blank 不 trim。
        let teacher = 'teacher: {
            let arr = ["teacherNames", "teachers", "teacherList"]
                .into_iter()
                .find_map(|k| o.get(k).and_then(Value::as_array));
            if let Some(arr) = arr {
                let names: Vec<String> = arr
                    .iter()
                    .filter_map(|it| content(Some(it)))
                    .filter(|s| !c::is_blank(s))
                    .collect();
                if !names.is_empty() {
                    break 'teacher names.join("/");
                }
            }
            let nested: Vec<String> = o
                .get("teacherDeepVms")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|it| {
                            let person = it.as_object()?.get("person")?.as_object()?;
                            let n = text(person, "nameZh")?;
                            let n = c::trim(&n).to_string();
                            if n.is_empty() {
                                None
                            } else {
                                Some(n)
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !nested.is_empty() {
                break 'teacher nested.join("/");
            }
            text(o, "teacher")
                .map(|s| c::trim(&s).to_string())
                .or_else(|| text(o, "personName").map(|s| c::trim(&s).to_string()))
                .unwrap_or_default()
        };

        let campus = text(o, "campus")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let building = text(o, "building")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let mut room_num = text(o, "room")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        if room_num.is_empty() {
            room_num = text(o, "customPlace")
                .map(|s| c::trim(&s).to_string())
                .unwrap_or_default();
        }
        let room = [campus, building, room_num]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        let source_start = text(o, "startDate")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let source_end = text(o, "endDate")
            .map(|s| c::trim(&s).to_string())
            .unwrap_or_default();
        let has_clock = Course::is_valid_time_range(&source_start, &source_end);
        let (start_time, end_time) = if has_clock {
            (source_start, source_end)
        } else {
            (String::new(), String::new())
        };

        let Some(day) = int_of(o, "weekday") else {
            continue;
        };
        let Some(start_node) = int_of(o, "startUnit") else {
            continue;
        };
        let Some(end_node) = int_of(o, "endUnit") else {
            continue;
        };
        if c::is_blank(&name) || !(1..=7).contains(&day) || start_node < 1 || end_node < start_node
        {
            continue;
        }

        let week_ranges: Vec<(i32, i32, i32)> = match o.get("weekIndexes") {
            Some(Value::Array(items)) => {
                let values: Vec<Option<i32>> = items
                    .iter()
                    .map(|it| content(Some(it)).and_then(|s| c::to_int(&s)))
                    .collect();
                if values.iter().any(|v| v.is_none() || v.unwrap() < 1) {
                    Vec::new()
                } else {
                    let mut weeks: Vec<i32> = values.into_iter().flatten().collect();
                    weeks.sort();
                    weeks.dedup();
                    weeks.into_iter().map(|w| (w, w, 0)).collect()
                }
            }
            other => parse_week_ranges(&content(other).unwrap_or_default()),
        };
        let credit = text(o, "credits")
            .and_then(|s| c::to_float(&s))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let note = format!(
            "{}{}",
            text(o, "lessonCode").unwrap_or_default(),
            text(o, "lessonRemark").unwrap_or_default()
        );
        for (start_week, end_week, week_type) in week_ranges {
            let mut course = Course::new(
                c::trim(&name),
                &room,
                &teacher,
                day.clamp(1, 7),
                start_node.max(1),
                end_node.max(start_node),
                start_week,
                end_week,
            );
            course.course_type = week_type;
            course.start_time = start_time.clone();
            course.end_time = end_time.clone();
            course.credit = credit;
            course.note = note.clone();
            out.push(course);
        }
    }
    out
}

/// confidence: print-data 100 / data.lessons 85 / HFUT 双层 95 / datum 80 / 0。
pub fn confidence(source: &str) -> i32 {
    if source.contains("studentTableVms") && source.contains("activities") {
        100
    } else if source.contains("data") && source.contains("\"lessons\"") {
        85
    } else if source.contains("scheduleList") && source.contains("lessonList") {
        95
    } else if source.contains("schedule-table/datum") {
        80
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("studentTableVms") {
        out.push("studentTableVms[].activities (AHU print-data)".to_string());
    }
    if source.contains("data") && source.contains("\"lessons\"") {
        out.push("data.lessons (AHU get-data metadata)".to_string());
    }
    if source.contains("scheduleList") {
        out.push("result.scheduleList".to_string());
    }
    if source.contains("lessonList") {
        out.push("result.lessonList".to_string());
    }
    if source.contains("schedule-table/datum") {
        out.push("ws/schedule-table/datum".to_string());
    }
    out
}

/// Eams5PathPrefix.DEFAULT(合工大形态)。
pub const DEFAULT_PREFIX: &str = "/eams5-student";
/// Eams5PathPrefix.STUDENT(安大/矿大北京短前缀)。
pub const STUDENT_PREFIX: &str = "/student";
/// fetch JS 占位符(UI 层模板共用)。
pub const EAMS5_PREFIX_PLACEHOLDER: &str = "__EAMS5_PREFIX__";

/// eams5PathPrefixFor(url) = Eams5PathPrefix.fromSchoolUrl。
pub fn path_prefix_for(url: &str) -> &'static str {
    let u = url.to_lowercase();
    if u.contains("/eams5-student") {
        return DEFAULT_PREFIX;
    }
    if u.contains("/for-std/") || u.contains("/student/") {
        return STUDENT_PREFIX;
    }
    DEFAULT_PREFIX
}
