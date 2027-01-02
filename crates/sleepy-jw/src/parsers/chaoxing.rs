//! JwChaoxingParser.kt(188 行, b356e2349)直译: 超星综合教务课表 JSON。
//! rows 单节粒度 → nodesByWeek 键控合并(防周×节笛卡尔积) → weekRuns 专属
//! 合段(口径同 JwWiseduParser.weekRuns, 与共享 split_week_runs 不同, 独立)。
//! JwChaoxingLegacyParser(CompatParsers L1387)消费 core-4 compat::chaoxing,
//! confidence/matchedFeatures 静态锚(不调生成)。confidence 基类默认 0。

use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexMap;
use serde_json::{Map, Value};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;

/// `JwWebViewLoginScreen.kt:1660-1803` `CHAOXING_FETCH_JS`(Kotlin 三引号原文,
/// 逐字节移植, 夹具锁)。`TYPE_CHAOXING` 分支 `onCapturePage` 直接
/// `evaluateFetchWithTimeout(wv, CHAOXING_FETCH_JS)`, 不含会话态参数。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/chaoxing_fetch.js");

/// Jsoup.parseBodyFragment(s).text().trim()(core-4 compat html 已收口)。
fn strip_html(s: &str) -> String {
    sleepy_core::wakeup::compat::html::parse_text(s)
}

/// JsonPrimitive.contentOrNull: 字符串原样, 数字/布尔走 JSON 打印, null 缺席。
fn primitive(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// field(vararg keys): 首个非 JsonNull 且非 blank 的键(不 trim 比较 blank)。
fn field<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| {
        map.get(*k)
            .filter(|v| !v.is_null() && !matches!(v, Value::String(s) if c::is_blank(s)))
    })
}

fn str_of(map: &Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(primitive)
        .map(|s| c::trim(&s).to_string())
        .unwrap_or_default()
}

fn integer(v: Option<&Value>) -> Option<i32> {
    v.and_then(primitive).and_then(|s| c::to_int(c::trim(&s)))
}

/// expandWeeks(:57-79): 数组形态逐元素 toIntOrNull; 串形态 matchEntire 段。
fn expand_weeks(v: Option<&Value>) -> Vec<i32> {
    match v {
        Some(Value::Array(items)) => {
            let mut weeks = Vec::new();
            for it in items {
                match primitive(it).and_then(|s| c::to_int(&s)) {
                    Some(w) => weeks.push(w),
                    None => return Vec::new(),
                }
            }
            if weeks
                .iter()
                .any(|w| !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(w))
            {
                return Vec::new();
            }
            let set: BTreeSet<i32> = weeks.into_iter().collect();
            set.into_iter().collect()
        }
        other => {
            let Some(raw) = other.and_then(primitive) else {
                return Vec::new();
            };
            let trimmed = c::trim(&raw);
            let zcstr = c::trim(trimmed.strip_suffix('周').unwrap_or(trimmed));
            if c::is_blank(zcstr) {
                return Vec::new();
            }
            let mut weeks: BTreeSet<i32> = BTreeSet::new();
            for part in zcstr.split([',', '，']) {
                let Some(m) = c::match_entire(
                    r"([0-9]+)(?:\s*[-～~]\s*([0-9]+)(?:\s*\(([单双])\))?)?",
                    c::trim(part),
                ) else {
                    return Vec::new();
                };
                let Some(first) = c::to_int(&m[1]) else {
                    return Vec::new();
                };
                let last_text = if m[2].is_empty() { &m[1] } else { &m[2] };
                let Some(last) = c::to_int(last_text) else {
                    return Vec::new();
                };
                if first <= 0 || last < first || last > EXPLICIT_SCHEDULE_RESOURCE_BOUND {
                    return Vec::new();
                }
                for w in first..=last {
                    if m[3] == "单" && w % 2 == 0 || m[3] == "双" && w % 2 == 1 {
                        continue;
                    }
                    weeks.insert(w);
                }
            }
            weeks.into_iter().collect()
        }
    }
}

/// weekRuns(:83-103): 连续段单段 = 每周; 整体等差 step=2 = 单/双周;
/// 其余拆多段每段 0。wisedu 同口径, 报告记档单点归属。
pub(crate) fn week_runs(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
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
    if weeks.len() >= 2 && (1..weeks.len()).all(|i| weeks[i] - weeks[i - 1] == 2) {
        let ty = if weeks[0] % 2 == 1 { 1 } else { 2 };
        return vec![(weeks[0], weeks[weeks.len() - 1], ty)];
    }
    runs.into_iter().map(|(a, b)| (a, b, 0)).collect()
}

pub fn generate(source: &str) -> Vec<Course> {
    let Ok(root) = c::lenient_json(source) else {
        return Vec::new();
    };
    let rows: &Vec<Value> = match &root {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("rows").and_then(Value::as_array) {
            Some(items) => items,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };

    struct Row {
        name: String,
        day: i32,
        node: i32,
        weeks: Vec<i32>,
        room: String,
        teacher: String,
    }

    let mut parsed: Vec<Row> = Vec::new();
    for el in rows {
        let Some(o) = el.as_object() else { continue };
        let name = strip_html(&str_of(o, "kcmc"));
        if c::is_blank(&name) {
            continue;
        }
        // 星期: xingqi 优先, 缺位回退 rqxl/100。显式坏值不回退。
        let day = match field(o, &["xingqi"]) {
            Some(v) => integer(Some(v)),
            None => integer(field(o, &["rqxl"])).map(|v| v / 100),
        };
        let Some(day) = day else { continue };
        if !(1..=7).contains(&day) {
            continue;
        }
        let node = match field(o, &["xjc", "djc"]) {
            Some(v) => integer(Some(v)),
            None => integer(field(o, &["rqxl"])).map(|v| if v > 99 { v % 100 } else { v }),
        };
        let Some(node) = node else { continue };
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node) {
            continue;
        }
        let weeks = expand_weeks(field(o, &["zcstr", "zc"]));
        if weeks.is_empty() {
            continue;
        }
        let campus = if field(o, &["xjc"]).is_none() && field(o, &["djc"]).is_some() {
            strip_html(&str_of(o, "xqmc"))
        } else {
            String::new()
        };
        let mut room = strip_html(&str_of(o, "croommc"));
        if !campus.is_empty() {
            room.push_str(&format!("（{campus}）"));
        }
        parsed.push(Row {
            name,
            day,
            node,
            weeks,
            room,
            teacher: strip_html(&str_of(o, "tmc")),
        });
    }

    // groupBy(Key): LinkedHashMap 首插序。
    let mut groups: IndexMap<(String, i32, String, String), Vec<Row>> = IndexMap::new();
    for row in parsed {
        groups
            .entry((
                row.name.clone(),
                row.day,
                row.teacher.clone(),
                row.room.clone(),
            ))
            .or_default()
            .push(row);
    }
    let mut result = Vec::new();
    for ((name, day, teacher, room), group) in groups {
        let mut nodes_by_week: BTreeMap<i32, BTreeSet<i32>> = BTreeMap::new();
        for row in &group {
            for &week in &row.weeks {
                nodes_by_week.entry(week).or_default().insert(row.node);
            }
        }
        // nodesByWeek.entries.groupBy { it.value.toList() }: 同节集合的周归并。
        let mut by_nodes: IndexMap<Vec<i32>, Vec<i32>> = IndexMap::new();
        for (week, nodes) in &nodes_by_week {
            by_nodes
                .entry(nodes.iter().copied().collect())
                .or_default()
                .push(*week);
        }
        for (nodes, weeks) in by_nodes {
            let mut blocks: Vec<(i32, i32)> = Vec::new();
            for node in nodes {
                match blocks.last_mut() {
                    Some(last) if node == last.1 + 1 => last.1 = node,
                    _ => blocks.push((node, node)),
                }
            }
            for (first, last) in blocks {
                for (sw, ew, ty) in week_runs(&weeks) {
                    let mut course = Course::new(&name, &room, &teacher, day, first, last, sw, ew);
                    course.course_type = ty;
                    result.push(course);
                }
            }
        }
    }
    // result.sortWith(compareBy(day, startNode, name)): 稳定排序。
    result.sort_by(|a, b| {
        (a.day, a.start_node, a.name.clone()).cmp(&(b.day, b.start_node, b.name.clone()))
    });
    result
}

/// JwChaoxingLegacyParser.generateCourseList = parseChaoxing 空则父类 markers 链。
pub fn legacy_generate(source: &str) -> Vec<Course> {
    sleepy_core::wakeup::compat::chaoxing::generate(source)
        .iter()
        .map(super::kingo::from_core)
        .collect()
}

/// WakeUpMarkerParser.confidence = WakeUpCompat.confidence(source, markers)。
pub fn legacy_confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &sleepy_core::wakeup::compat::chaoxing::MARKERS)
}

pub fn legacy_matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &sleepy_core::wakeup::compat::chaoxing::MARKERS)
}
