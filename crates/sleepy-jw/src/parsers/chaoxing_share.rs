//! JwChaoxingShareParser.kt(37 行) + JwChaoxingShareCapture.kt(58 行)直译:
//! 公开分享 LessonArray; mergeCourseWeeks = weeks.rs 共享单点(splitWeekRuns
//! 同口径), 禁止再写第二份。URL_PATTERN/FETCH_JS 常量逐字, 夹具字节对位锁。

use fancy_regex::Regex;

use crate::course::Course;
use crate::weeks::{merge_course_weeks, split_week_runs};

use super::common as c;

/// JwChaoxingShareCapture.URL_PATTERN(Kotlin 三引号原文, 反斜杠逐字)。
pub const URL_PATTERN: &str = r"^https?://kb\.chaoxing\.com/[^?#]*\.html\?[^#]+(?:#.*)?$";

/// JwChaoxingShareCapture.FETCH_JS(Kotlin 三引号原文, 首尾换行含在内)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/chaoxing_share_fetch.js");

pub fn is_share_url(url: &str) -> bool {
    Regex::new(URL_PATTERN)
        .map(|re| re.is_match(url).unwrap_or(false))
        .unwrap_or(false)
}

fn text(map: &serde_json::Map<String, serde_json::Value>, key: &str) -> String {
    match map.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub fn generate(source: &str) -> Vec<Course> {
    // runCatching { Json.parseToJsonElement(source) as? JsonArray }.
    let Ok(serde_json::Value::Array(rows)) = serde_json::from_str::<serde_json::Value>(source)
    else {
        return Vec::new();
    };
    let mut courses = Vec::new();
    for element in rows {
        let Some(row) = element.as_object() else {
            continue;
        };
        let name = text(row, "name");
        let Some(day) = c::to_int(&text(row, "dayOfWeek")) else {
            continue;
        };
        let Some(begin) = c::to_int(&text(row, "beginNumber")) else {
            continue;
        };
        let Some(length) = c::to_int(&text(row, "length")) else {
            continue;
        };
        let end = begin as i64 + length as i64 - 1;
        if c::is_blank(&name)
            || !(1..=7).contains(&day)
            || begin <= 0
            || length <= 0
            || end > i32::MAX as i64
        {
            continue;
        }
        let mut weeks: Vec<i32> = Vec::new();
        let mut failed = false;
        for part in text(row, "weeks").split(',') {
            match c::to_int(c::trim(part)) {
                Some(w) if (1..=366).contains(&w) => weeks.push(w),
                _ => {
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            continue;
        }
        let lessons = split_week_runs(&weeks);
        let room = text(row, "location") + &text(row, "onlineLocation");
        for run in lessons {
            let mut course = Course::new(
                &name,
                &room,
                &text(row, "teacherName"),
                day,
                begin,
                end as i32,
                run.start_week,
                run.end_week,
            );
            course.course_type = run.course_type;
            courses.push(course);
        }
    }
    merge_course_weeks(&courses)
}
