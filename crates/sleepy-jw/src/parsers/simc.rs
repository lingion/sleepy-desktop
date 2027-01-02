//! JwSimcParser.kt(99 行, b356e2349)直译: TaskActivity 变体自有周原点
//! (marshal origin/from/to), 节次重映射与四种扩展时段; 学分从 .grid 表
//! 按名前缀取最后命中行。解码复用 classic decodedActivities(单点接缝,
//! defaultUnitCount=14); 周位图 repeat(2) 前缀补零交共享位图解码。

use std::collections::{BTreeMap, BTreeSet};

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::script::source::ScriptSource;

use super::common as c;

const PERIOD_TIMES: [(&str, &str); 10] = [
    ("08:30", "09:15"),
    ("09:15", "10:00"),
    ("10:15", "11:00"),
    ("11:00", "11:45"),
    ("13:00", "13:45"),
    ("13:45", "14:30"),
    ("14:45", "15:30"),
    ("15:30", "16:15"),
    ("16:15", "17:00"),
    ("17:00", "17:45"),
];

/// Identity(:7-10): linkedMapOf 首插序 = IndexMap; 此处保序 Vec 键去重。
#[derive(Clone, PartialEq)]
struct Identity {
    name: String,
    teacher: String,
    room: String,
    day: i32,
    credit: f32,
    start_time: String,
    end_time: String,
}

/// weeks(:20-35): marshal 缺席/位图非法/原点非正/区间倒挂 → ""。
/// repeat(2) 非 drop(2); 前缀补 '0' 对齐共享解码(索引 i>=1 即周 i)。
fn weeks_bitmap(bitmap: &str, marshal: &Option<Vec<i32>>) -> String {
    let Some(values) = marshal else {
        return String::new();
    };
    let origin = values[0] as i64;
    let from = values[1] as i64;
    let to = values[2] as i64;
    if bitmap.is_empty()
        || bitmap.chars().any(|ch| ch != '0' && ch != '1')
        || origin <= 0
        || from <= 0
        || to < from
    {
        return String::new();
    }
    let first = origin + from - 2;
    let last = origin + to - 2;
    if first < 0 || last >= bitmap.chars().count() as i64 * 2 {
        return String::new();
    }
    let repeated: Vec<char> = bitmap
        .chars()
        .cycle()
        .take(bitmap.chars().count() * 2)
        .collect();
    let mut out = String::from("0");
    for week in 1..=to {
        let index = (origin + week - 2) as usize;
        out.push(if week < from { '0' } else { repeated[index] });
    }
    out
}

/// generateCourseList(:37-94)。
pub fn generate(source: &str) -> Vec<Course> {
    let marshal = ScriptSource::new(source).marshal_arguments();
    if marshal.is_none() {
        return Vec::new();
    }
    let doc = Html::parse_document(source);
    let credit_rows: Vec<(String, f32)> = ch::select_first(&doc, ".grid > table")
        .map(|table| {
            ch::element_select(table, "tr")
                .into_iter()
                .skip(1)
                .filter_map(|row| {
                    let cells = ch::element_select(row, "td");
                    if cells.len() < 4 {
                        return None;
                    }
                    let credit_text = ch::text(cells[3]);
                    let credit =
                        c::to_float(&credit_text).filter(|v| v.is_finite() && *v >= 0.0)?;
                    let code = c::trim(&ch::text(cells[0])).to_string();
                    let name = c::trim(&ch::text(cells[2])).to_string();
                    if name.is_empty() {
                        None
                    } else {
                        let key = if code.is_empty() {
                            name
                        } else {
                            format!("{name}({code})")
                        };
                        Some((key, credit))
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // Identity → week → 节次集合(BTreeMap/BTreeSet 对位 sortedMapOf/sortedSetOf)。
    let mut schedules: Vec<(Identity, BTreeMap<i32, BTreeSet<i32>>)> = Vec::new();
    let transform = |bitmap: &str| weeks_bitmap(bitmap, &marshal);
    for (name, teacher, room, weeks, indices) in
        crate::ecupl::classic::decoded_activities_for_simc(source, Some(14), &transform)
    {
        let credit = credit_rows
            .iter()
            .rev()
            .find(|(key, _)| name.starts_with(key.as_str()))
            .map(|(_, credit)| *credit)
            .unwrap_or(0.0);
        // groupBy rawDay → toSortedMap。
        let mut by_day: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        for (raw_day, raw) in &indices {
            by_day.entry(*raw_day).or_default().push(*raw);
        }
        for (raw_day, raws) in by_day {
            let nodes: BTreeSet<i32> = raws
                .iter()
                .map(|raw| {
                    if *raw == 13 {
                        10
                    } else if *raw < 9 {
                        raw + 1
                    } else {
                        raw + 2
                    }
                })
                .collect();
            let special: Option<(Vec<i32>, &str, &str)> = if nodes.len() == 1 {
                match *nodes.iter().next().unwrap() {
                    11 => Some(((1..=5).collect(), "07:00", "13:30")),
                    12 => Some(((6..=10).collect(), "14:00", "20:30")),
                    13 => Some(((1..=8).collect(), "08:15", "15:30")),
                    14 => Some(((9..=10).collect(), "16:00", "22:00")),
                    _ => None,
                }
            } else {
                None
            };
            let key = Identity {
                name: name.clone(),
                teacher: teacher.clone(),
                room: room.clone(),
                day: raw_day + 1,
                credit,
                start_time: special
                    .as_ref()
                    .map(|s| s.1.to_string())
                    .unwrap_or_default(),
                end_time: special
                    .as_ref()
                    .map(|s| s.2.to_string())
                    .unwrap_or_default(),
            };
            let entry = match schedules.iter_mut().find(|(k, _)| *k == key) {
                Some((_, weeks_map)) => weeks_map,
                None => {
                    schedules.push((key, BTreeMap::new()));
                    &mut schedules.last_mut().unwrap().1
                }
            };
            for week in &weeks {
                let set = entry.entry(*week).or_default();
                match &special {
                    Some((slots, _, _)) => set.extend(slots.iter().copied()),
                    None => set.extend(nodes.iter().copied()),
                }
            }
        }
    }
    let name_cleanup = c::java_regex(r"\(([0-9]{4})\)\((.*?)\)");
    let mut out: Vec<Course> = Vec::new();
    for (key, weeks_map) in &schedules {
        for (week, nodes) in weeks_map {
            let mut ranges: Vec<(i32, i32)> = Vec::new();
            for node in nodes {
                match ranges.last() {
                    Some(&(first, last)) if last != 4 && *node == last + 1 => {
                        let idx = ranges.len() - 1;
                        ranges[idx] = (first, *node);
                    }
                    _ => ranges.push((*node, *node)),
                }
            }
            for (first, last) in ranges {
                let (start, end) = if !key.start_time.is_empty() && !key.end_time.is_empty() {
                    (key.start_time.as_str(), key.end_time.as_str())
                } else if (1..=PERIOD_TIMES.len() as i32).contains(&first)
                    && (1..=PERIOD_TIMES.len() as i32).contains(&last)
                {
                    (
                        PERIOD_TIMES[(first - 1) as usize].0,
                        PERIOD_TIMES[(last - 1) as usize].1,
                    )
                } else {
                    ("", "")
                };
                let cleaned = name_cleanup.replace_all(&key.name, "").to_string();
                let mut course = Course::new(
                    &cleaned,
                    &key.room,
                    &key.teacher,
                    key.day,
                    first,
                    last,
                    *week,
                    *week,
                );
                course.start_time = start.to_string();
                course.end_time = end.to_string();
                course.credit = key.credit;
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:96)。
pub fn confidence(source: &str) -> i32 {
    if ScriptSource::new(source).marshal_arguments().is_some() && source.contains("TaskActivity") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:97-98)。
pub fn matched_features(source: &str) -> Vec<String> {
    if ScriptSource::new(source).marshal_arguments().is_some() {
        vec![
            "declared-simc".to_string(),
            "table.marshalTable(origin,from,to)".to_string(),
        ]
    } else {
        Vec::new()
    }
}
