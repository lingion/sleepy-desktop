//! JwStudIpParser.kt(152 行)直译: Stud.IP 核心 REST 个人课表(包装 JSON + 典型周)。
//! JSON 按安卓 org.json 语义解析(JSONObject.keys 为插入序); 授课期的秒数按
//! Europe/Berlin 本地日期换算(私有时区规则, 不引入新依赖); 周数上限取资源界 366。
//! 秒数与日期换算全部 checked, 超界返回 None, 不 panic。

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::orgjson::{android_object, AndroidValue};

use super::common as c;

const WRAPPER_FLAG: &str = "sleepyStudIp";
const KEY_SCHEDULE: &str = "schedule";
const KEY_SEMESTER_BEGIN: &str = "semesterBegin";
const KEY_SEMESTER_END: &str = "semesterEnd";
const CONTENT_NUMBER_PREFIX: &str = r"^([0-9][0-9.\-]*)\s+(.+)$";
const TRAILING_PAREN_GROUP: &str = r"\(([^()]*)\)\s*$";
const ANY_PAREN_GROUP: &str = r"\(([^()]*)\)";
const BERLIN_WINTER_OFFSET: i64 = 3600;
const BERLIN_SUMMER_OFFSET: i64 = 7200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeachingPeriod {
    pub monday: NaiveDate,
    pub first_day: i32,
    pub last_day: i32,
    pub weeks: i32,
}

/// generateCourseList(:30-50)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = parse_root(source) else {
        return Vec::new();
    };
    let Some(period) = teaching_period(&root) else {
        return Vec::new();
    };
    let Some(schedule) = schedule_entries(&root) else {
        return Vec::new();
    };
    if !looks_like_schedule(&schedule) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (key, bucket) in &schedule {
        let Ok(index) = key.parse::<i32>() else {
            continue;
        };
        let day = index + 1;
        let start_week = if day < period.first_day { 2 } else { 1 };
        let trim = i32::from(day > period.last_day);
        let end_week = period.weeks - trim;
        if start_week > end_week {
            continue;
        }
        let AndroidValue::Object(entries) = bucket else {
            continue;
        };
        for (_, entry) in entries {
            if let Some(course) = parse_entry(entry, day, start_week, end_week) {
                out.push(course);
            }
        }
    }
    out
}

/// confidence(:38-39): 授课期 + 课表对象同时成立为 90, 否则 0。
pub fn confidence(source: &str) -> i32 {
    let Some(root) = parse_root(source) else {
        return 0;
    };
    let Some(schedule) = schedule_entries(&root) else {
        return 0;
    };
    if teaching_period(&root).is_some() && looks_like_schedule(&schedule) {
        90
    } else {
        0
    }
}

/// matchedFeatures(:41-42)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["studip:wrapped-schedule-json".to_string()]
    } else {
        Vec::new()
    }
}

/// teachingPeriod(root)(:130-141): 包装标记 + 秒数 → 周一起算的授课期。
pub fn teaching_period(root: &AndroidValue) -> Option<TeachingPeriod> {
    if !is_wrapped(root) {
        return None;
    }
    let begin = epoch_seconds(root.object_get(KEY_SEMESTER_BEGIN))?;
    let end = epoch_seconds(root.object_get(KEY_SEMESTER_END))?;
    if begin <= 0 || end <= begin {
        return None;
    }
    let first = berlin_local_date(begin)?;
    let last = berlin_local_date(end)?;
    let back = i64::from(first.weekday().num_days_from_monday());
    let monday = first.checked_sub_signed(Duration::try_days(back)?)?;
    let days = last.signed_duration_since(monday).num_days();
    let weeks = days.checked_div(7)?.checked_add(1)?;
    if !(1..=i64::from(EXPLICIT_SCHEDULE_RESOURCE_BOUND)).contains(&weeks) {
        return None;
    }
    Some(TeachingPeriod {
        monday,
        first_day: first.weekday().number_from_monday() as i32,
        last_day: last.weekday().number_from_monday() as i32,
        weeks: i32::try_from(weeks).ok()?,
    })
}

/// splitContent(:105-115): "<编号> <课名> (<教师>)"; 编号与教师括号都可能缺失。
pub fn split_content(content: &str) -> (String, String) {
    let prefix = c::java_regex(CONTENT_NUMBER_PREFIX);
    let without_number = prefix
        .captures(content)
        .ok()
        .flatten()
        .and_then(|caps| caps.get(2))
        .map(|m| m.as_str())
        .unwrap_or(content);
    let trailing = c::java_regex(TRAILING_PAREN_GROUP);
    if let Some(caps) = trailing.captures(without_number).ok().flatten() {
        let teacher = caps
            .get(1)
            .map(|m| c::trim(m.as_str()).to_string())
            .unwrap_or_default();
        let start = caps.get(0).map(|m| m.start()).unwrap_or(0);
        let name = c::trim(&without_number[..start]).to_string();
        return (name, teacher);
    }
    (c::trim(without_number).to_string(), String::new())
}

/// extractRooms(:117-120): 所有括号分组去空白、去空项, 以 "/" 连接。
pub fn extract_rooms(title: &str) -> String {
    let paren = c::java_regex(ANY_PAREN_GROUP);
    paren
        .captures_iter(title)
        .flatten()
        .filter_map(|caps| caps.get(1).map(|m| c::trim(m.as_str()).to_string()))
        .filter(|room| !room.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn parse_root(source: &str) -> Option<AndroidValue> {
    android_object(source).map(AndroidValue::Object)
}

fn is_wrapped(root: &AndroidValue) -> bool {
    match root.object_get(WRAPPER_FLAG) {
        Some(AndroidValue::Bool(flag)) => *flag,
        Some(text @ AndroidValue::Str(_)) => text
            .get_string()
            .is_some_and(|value| value.eq_ignore_ascii_case("true")),
        _ => false,
    }
}

fn schedule_entries(root: &AndroidValue) -> Option<Vec<(String, AndroidValue)>> {
    match root.object_get(KEY_SCHEDULE)? {
        AndroidValue::Object(entries) => Some(entries.clone()),
        AndroidValue::Array(items) if (1..=7).contains(&items.len()) => Some(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item.clone()))
                .collect(),
        ),
        _ => None,
    }
}

fn looks_like_schedule(entries: &[(String, AndroidValue)]) -> bool {
    if entries.iter().any(|(key, _)| !is_weekday_key(key)) {
        return false;
    }
    entries.iter().any(|(_, bucket)| match bucket {
        AndroidValue::Object(ids) => ids.iter().any(|(_, entry)| {
            ["start", "end", "content", "title"]
                .into_iter()
                .all(|field| entry.object_get(field).is_some())
        }),
        _ => false,
    })
}

fn is_weekday_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some('0'..='6'), None))
}

fn parse_entry(entry: &AndroidValue, day: i32, start_week: i32, end_week: i32) -> Option<Course> {
    let AndroidValue::Object(_) = entry else {
        return None;
    };
    if opt_string(entry, "type") != "sem" {
        return None;
    }
    let start_raw = int_value(entry.object_get("start"))?;
    let end_raw = int_value(entry.object_get("end"))?;
    let start_time = hhmm_to_clock(start_raw)?;
    let end_time = hhmm_to_clock(end_raw)?;
    if !Course::is_valid_time_range(&start_time, &end_time) {
        return None;
    }
    let content = match entry.object_get("content") {
        Some(value @ AndroidValue::Str(_)) => c::trim(&value.get_string()?).to_string(),
        _ => return None,
    };
    if content.is_empty() {
        return None;
    }
    let (name, teacher) = split_content(&content);
    if name.is_empty() {
        return None;
    }
    let title = c::trim(&opt_string(entry, "title")).to_string();
    let room = extract_rooms(&title);
    let mut course = Course::new(&name, &room, &teacher, day, 1, 2, start_week, end_week);
    course.start_time = start_time;
    course.end_time = end_time;
    Some(course)
}

fn opt_string(entry: &AndroidValue, key: &str) -> String {
    entry
        .object_get(key)
        .map(AndroidValue::opt_string)
        .unwrap_or_default()
}

fn int_value(value: Option<&AndroidValue>) -> Option<i32> {
    match value? {
        AndroidValue::Int(number) => Some(*number),
        AndroidValue::Long(number) => i32::try_from(*number).ok(),
        text @ AndroidValue::Str(_) => text.get_string()?.parse::<i32>().ok(),
        _ => None,
    }
}

fn epoch_seconds(value: Option<&AndroidValue>) -> Option<i64> {
    match value? {
        AndroidValue::Int(number) => Some(i64::from(*number)),
        AndroidValue::Long(number) => Some(*number),
        _ => None,
    }
}

fn hhmm_to_clock(value: i32) -> Option<String> {
    if value < 0 {
        return None;
    }
    let hour = value / 100;
    let minute = value % 100;
    if (0..=23).contains(&hour) && (0..=59).contains(&minute) {
        Some(format!("{hour:02}:{minute:02}"))
    } else {
        None
    }
}

/// Europe/Berlin 的 UTC 偏移秒数: 三月最后一个周日 01:00 UTC(含)到十月最后一个周日
/// 01:00 UTC(不含)为夏令时 +2 小时, 其余为 +1 小时。
fn berlin_offset_seconds(epoch_seconds: i64) -> Option<i64> {
    let instant = DateTime::<Utc>::from_timestamp(epoch_seconds, 0)?;
    let year = instant.year();
    let summer_start = last_sunday_at_one_utc(year, 3)?;
    let summer_end = last_sunday_at_one_utc(year, 10)?;
    Some(if (summer_start..summer_end).contains(&epoch_seconds) {
        BERLIN_SUMMER_OFFSET
    } else {
        BERLIN_WINTER_OFFSET
    })
}

fn berlin_local_date(epoch_seconds: i64) -> Option<NaiveDate> {
    let offset = berlin_offset_seconds(epoch_seconds)?;
    let local = DateTime::<Utc>::from_timestamp(epoch_seconds.checked_add(offset)?, 0)?;
    Some(local.date_naive())
}

fn last_sunday_at_one_utc(year: i32, month: u32) -> Option<i64> {
    let last_day = NaiveDate::from_ymd_opt(year, month, 31)?;
    let back = i64::from(last_day.weekday().num_days_from_sunday());
    let sunday = last_day.checked_sub_signed(Duration::try_days(back)?)?;
    Some(sunday.and_hms_opt(1, 0, 0)?.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;

    use super::berlin_offset_seconds;

    fn epoch(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text)
            .expect("rfc3339 fixture")
            .timestamp()
    }

    #[test]
    fn berlin_offset_switches_to_summer_at_the_march_transition() {
        assert_eq!(
            Some(3600),
            berlin_offset_seconds(epoch("2026-03-29T00:59:59Z"))
        );
        assert_eq!(
            Some(7200),
            berlin_offset_seconds(epoch("2026-03-29T01:00:00Z"))
        );
    }

    #[test]
    fn berlin_offset_returns_to_winter_at_the_october_transition() {
        assert_eq!(
            Some(7200),
            berlin_offset_seconds(epoch("2026-10-25T00:59:59Z"))
        );
        assert_eq!(
            Some(3600),
            berlin_offset_seconds(epoch("2026-10-25T01:00:00Z"))
        );
    }
}
