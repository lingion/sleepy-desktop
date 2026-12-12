//! Data model mirroring Room entities at Android v1.1.0.
//! Evidence: CourseEntity.kt:13-129, TimeTableEntity.kt:13-79, PeriodTableEntity.kt:22-46.

use serde::{Deserialize, Serialize};

/// Course occurrence type. Android CourseEntity.type (0..=3).
/// Parsers default missing type to Explicit (3), NOT Weekly (0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum WeekType {
    Weekly = 0,
    Odd = 1,
    Even = 2,
    Explicit = 3,
}

/// A course row. `step` is a SPAN (duration in nodes), never an end node;
/// end node = start_node + step - 1 (TimeTableUtils contract).
/// `own_time` and `is_irregular_time` always share the same value on Android;
/// here a single field with a derived accessor prevents drift (CourseEntity.kt:96-98).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub id: i64,
    pub group_id: String,
    pub table_id: i64,
    pub course_name: String,
    pub teacher: String,
    pub room: String,
    pub note: String,
    pub alias: String,
    pub day: i32,
    pub start_node: i32,
    pub step: i32,
    pub start_week: i32,
    pub end_week: i32,
    pub week_type: WeekType,
    pub color: String,
    pub color_mode: i32,
    pub own_time: bool,
    pub is_irregular_node: bool,
    pub start_time: String,
    pub end_time: String,
    pub credit: f32,
    pub level: i32,
    pub fixed_date: Option<String>,
    pub selected_weeks: String,
}

impl Course {
    /// Android keeps ownTime == isIrregularTime invariant; derive, never store twice.
    pub fn is_irregular_time(&self) -> bool {
        self.own_time
    }

    /// End node is derived from span. Never stored.
    pub fn end_node(&self) -> i32 {
        self.start_node + self.step - 1
    }
}