//! JwUndergradClockParser.kt(111 行, b356e2349)直译: shsmu/ygu 两个
//! 日期与楼栋依赖钟表的声明协议。confidence/matchedFeatures 继承基类 0/空。
//! shsmuPeriods 已在 periods.rs 落地(单点), yguPeriods/yguSpecialPeriods
//! 为 companion 私有表, 此处对位保留。

use chrono::{Datelike, NaiveDateTime};
use serde_json::{Map, Value};

use crate::calendar::shsmu;
use crate::course::Course;
use crate::orgjson;
use crate::periods::shsmu_periods;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// companion yguPeriods(:101-105)。
const YGU_PERIODS: [(&str, &str); 11] = [
    ("08:10", "08:55"),
    ("09:00", "09:45"),
    ("10:20", "11:05"),
    ("11:15", "12:00"),
    ("14:00", "14:45"),
    ("14:50", "15:35"),
    ("15:55", "16:40"),
    ("16:45", "17:30"),
    ("18:30", "19:15"),
    ("19:20", "20:05"),
    ("20:10", "20:55"),
];

/// companion yguSpecialPeriods(:106-109): 第 3/4 节改楼栋时刻。
const YGU_SPECIAL_PERIODS: [(&str, &str); 11] = [
    ("08:10", "08:55"),
    ("09:00", "09:45"),
    ("10:05", "10:50"),
    ("10:55", "11:40"),
    ("14:00", "14:45"),
    ("14:50", "15:35"),
    ("15:55", "16:40"),
    ("16:45", "17:30"),
    ("18:30", "19:15"),
    ("19:20", "20:05"),
    ("20:10", "20:55"),
];

/// generateCourseList(:11-18): JSONObject 失败回空, 按协议分发。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    match protocol {
        "shsmu" => parse_shsmu(&root),
        "ygu" => parse_ygu(&root),
        _ => Vec::new(),
    }
}

/// JSONObject.text(:91): isNull → "", 否则 optString(key).trim()。
/// isNull(key) = 键缺位或值为 JSONObject.NULL; API35 口径 optString 对
/// 显式 null 返回 "null" 串, 故此前置守卫必须先行(基线原文)。
fn text(map: &Map<String, Value>, key: &str) -> String {
    if map.get(key).map(Value::is_null).unwrap_or(true) {
        return String::new();
    }
    c::trim(&c::opt_string(map, key)).to_string()
}

/// dateTime(:86-89): 整串 `\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}`,
/// 空格换 T 后 LocalDateTime.parse(ISO 严格, 24:00 与 2 月 30 日拒绝)。
fn date_time(value: &str) -> Option<NaiveDateTime> {
    let m = c::match_entire(r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}", value)?;
    let normalized = m[0].replace(' ', "T");
    // LocalDateTime.parse 接受秒 0-59; chrono %S 接受闰秒 60, 需显式拒绝。
    let seconds: u32 = normalized[17..19].parse().ok()?;
    if seconds > 59 {
        return None;
    }
    NaiveDateTime::parse_from_str(&normalized, "%Y-%m-%dT%H:%M:%S").ok()
}

/// parseShsmu(:20-48): 参考日经 JwShsmuCaptureCalendar.resolve, 每行一门
/// 绝对日期课; 双端钟点无论是否命中校钟都保留。
fn parse_shsmu(root: &Map<String, Value>) -> Vec<Course> {
    let Some(reference_date) = shsmu::resolve(root) else {
        return Vec::new();
    };
    let Some(list) = c::opt_array(root, "list") else {
        return Vec::new();
    };
    let periods = shsmu_periods();
    let mut output = Vec::new();
    for item in list {
        let Some(item) = item.as_object() else {
            continue;
        };
        let name = text(item, "Curriculum");
        if name.is_empty() {
            continue;
        }
        let Some(start) = date_time(&text(item, "Start")) else {
            continue;
        };
        let Some(end) = date_time(&text(item, "End")) else {
            continue;
        };
        if start.date() != end.date() || end <= start {
            continue;
        }
        let days = (start.date() - reference_date).num_days();
        if !(0..366 * 7).contains(&days) {
            continue;
        }
        let week = (days / 7) as i32 + 1;
        let start_time = start.format("%H:%M").to_string();
        let end_time = end.format("%H:%M").to_string();
        if !Course::is_valid_time_range(&start_time, &end_time) {
            continue;
        }
        let first = periods
            .iter()
            .position(|row| row.1 == start_time)
            .map(|i| i as i32 + 1)
            .unwrap_or(0);
        let last = periods
            .iter()
            .position(|row| row.2 == end_time)
            .map(|i| i as i32 + 1)
            .unwrap_or(0);
        let (start_node, end_node) = if first > 0 && last >= first {
            (first, last)
        } else {
            (1, 2)
        };
        let mut course = Course::new(
            &name,
            &text(item, "ClassroomAcademy"),
            &text(item, "Teacher"),
            start.weekday().number_from_monday() as i32,
            start_node,
            end_node,
            week,
            week,
        );
        course.start_time = start_time;
        course.end_time = end_time;
        output.push(course);
    }
    output
}

/// parseYgu(:50-84): data[].weekList[].kcbVoList[], 楼栋特钟,
/// nodes 末节 >11 丢弃, 输出 distinct() 全序去重。
fn parse_ygu(root: &Map<String, Value>) -> Vec<Course> {
    let Some(data) = c::opt_array(root, "data") else {
        return Vec::new();
    };
    let mut output: Vec<Course> = Vec::new();
    for day_entry in data {
        let Some(weeks) = day_entry
            .as_object()
            .and_then(|o| c::opt_array(o, "weekList"))
        else {
            continue;
        };
        for week_entry in weeks {
            let Some(records) = week_entry
                .as_object()
                .and_then(|o| c::opt_array(o, "kcbVoList"))
            else {
                continue;
            };
            for record in records {
                let Some(record) = record.as_object() else {
                    continue;
                };
                let name = text(record, "kcmc");
                let Some(day) = c::to_int(&text(record, "xq")) else {
                    continue;
                };
                if name.is_empty() || !(1..=7).contains(&day) {
                    continue;
                }
                let parity = match text(record, "dsz").as_str() {
                    "" | "全" => 0,
                    "单" => 1,
                    "双" => 2,
                    _ => continue,
                };
                let nodes = school_node_ranges(&text(record, "jcs"));
                let week_ranges = school_week_ranges(&text(record, "zcs"), false);
                if nodes.is_empty()
                    || nodes.iter().any(|&(_, last)| last > 11)
                    || week_ranges.is_empty()
                {
                    continue;
                }
                let room = text(record, "jsmc").replace(' ', "");
                let special = ["文科楼", "商学楼", "音艺楼", "行政楼", "操场"]
                    .iter()
                    .any(|b| room.contains(b));
                let periods = if special {
                    &YGU_SPECIAL_PERIODS
                } else {
                    &YGU_PERIODS
                };
                for &(first_node, last_node) in &nodes {
                    for &(first_week, last_week, _) in &week_ranges {
                        if !(first_week..=last_week)
                            .any(|week| parity == 0 || week % 2 == parity % 2)
                        {
                            continue;
                        }
                        let mut course = Course::new(
                            &name,
                            &room,
                            &text(record, "rkls"),
                            day,
                            first_node,
                            last_node,
                            first_week,
                            last_week,
                        );
                        course.course_type = parity;
                        course.start_time = periods[(first_node - 1) as usize].0.to_string();
                        course.end_time = periods[(last_node - 1) as usize].1.to_string();
                        if !output.contains(&course) {
                            output.push(course);
                        }
                    }
                }
            }
        }
    }
    output
}

/// 基类 confidence(:41)=0, matchedFeatures(:47)=空。
pub fn confidence(_source: &str) -> i32 {
    0
}

pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
