//! JwCourse.kt(b356e2349)对位 — 教务解析中间结构(wakeup Course 精简复刻)。
//! 对位 sleepy-jw/src/course.rs(jw-0 已搬副本, 本批独立持有, core 不依赖 jw)。

use fancy_regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct JwCourse {
    pub name: String,
    pub room: String,
    pub teacher: String,
    pub day: i32,
    pub start_node: i32,
    pub end_node: i32,
    pub start_week: i32,
    pub end_week: i32,
    /// 0=每周 1=单周 2=双周
    pub course_type: i32,
    /// 学校提供的真实时刻; 仅节次课表为空串。
    pub start_time: String,
    pub end_time: String,
    pub credit: f32,
    pub note: String,
}

impl JwCourse {
    pub fn new(
        name: &str,
        room: &str,
        teacher: &str,
        day: i32,
        start_node: i32,
        end_node: i32,
        start_week: i32,
        end_week: i32,
    ) -> Self {
        Self {
            name: name.to_string(),
            room: room.to_string(),
            teacher: teacher.to_string(),
            day,
            start_node,
            end_node,
            start_week,
            end_week,
            course_type: 0,
            start_time: String::new(),
            end_time: String::new(),
            credit: 0.0,
            note: String::new(),
        }
    }

    #[allow(dead_code)]
    pub fn has_actual_time(&self) -> bool {
        !self.start_time.is_empty() && !self.end_time.is_empty()
    }

    pub fn is_valid_time_range(start: &str, end: &str) -> bool {
        static RE: OnceLock<Regex> = OnceLock::new();
        // Kotlin Regex.matches = matchEntire; 双向锚定。
        let re = RE.get_or_init(|| Regex::new(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z").expect("clock regex"));
        re.is_match(start).unwrap_or(false)
            && re.is_match(end).unwrap_or(false)
            && start < end
    }
}
