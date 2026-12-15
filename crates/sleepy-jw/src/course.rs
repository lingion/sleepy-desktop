//! JwCourse: intermediate parsed course record. Kotlin parity: JwCourse.kt (b356e2349).

use std::sync::OnceLock;

use fancy_regex::Regex;

#[derive(Debug, Clone, PartialEq)]
pub struct Course {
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
    pub start_time: String,
    pub end_time: String,
    pub credit: f32,
    pub note: String,
}

impl Course {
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

    pub fn has_actual_time(&self) -> bool {
        !self.start_time.is_empty() && !self.end_time.is_empty()
    }

    pub fn is_valid_time_range(start: &str, end: &str) -> bool {
        static RE: OnceLock<Regex> = OnceLock::new();
        // Kotlin Regex.matches = matchEntire; anchor both ends.
        let re = RE.get_or_init(|| {
            Regex::new(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z").expect("clock regex")
        });
        re.is_match(start).unwrap_or(false) && re.is_match(end).unwrap_or(false) && start < end
    }
}
