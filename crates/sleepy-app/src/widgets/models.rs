//! WidgetContent.kt(b356e2349)渲染数据模型逐字段对位。
//! 数据由窗口宿主组装, 纯逻辑/渲染端只消费模型不读数据库。
//! 主题平台派生归 theme/渲染接线; 学期状态复用 desktop 提醒批同口径 DateUtils 实现。

use chrono::{Datelike, NaiveDate};
use sleepy_core::model::Course;

pub use crate::desktop::reminder::SemesterStatus;
use crate::theme::palette::KEY_DEFAULT;
use crate::widgets::appearance::TodayWidgetAppearance;

/// WeekDisplayStatus(WeekDisplayResolver.kt:22-27)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeekDisplayStatus {
    #[default]
    Normal,
    NearestBusyDay,
}

/// WidgetData(WidgetContent.kt:30-68)。
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetData {
    pub date: NaiveDate,
    pub courses: Vec<Course>,
    pub time_json: String,
    pub has_table: bool,
    pub is_dark: bool,
    pub theme_key: String,
    pub semester_status: SemesterStatus,
    pub is_today: bool,
    pub is_grey: bool,
    pub week_display_status: WeekDisplayStatus,
    pub appearance: Option<TodayWidgetAppearance>,
    pub nearest_busy_target_date: Option<NaiveDate>,
}

impl WidgetData {
    pub fn new(date: NaiveDate, courses: Vec<Course>, time_json: String, has_table: bool) -> Self {
        Self {
            date,
            courses,
            time_json,
            has_table,
            is_dark: false,
            theme_key: KEY_DEFAULT.into(),
            semester_status: SemesterStatus::InRange,
            is_today: true,
            is_grey: false,
            week_display_status: WeekDisplayStatus::Normal,
            appearance: None,
            nearest_busy_target_date: None,
        }
    }

    /// dateLabel = monthValue/dayOfMonth。
    pub fn date_label(&self) -> String {
        format!("{}/{}", self.date.month(), self.date.day())
    }
}

/// DayData(WidgetContent.kt:159-171)。isToday/isTomorrow 由显式 today 注入。
#[derive(Debug, Clone, PartialEq)]
pub struct DayData {
    pub date: NaiveDate,
    pub day_of_week: i32,
    pub courses: Vec<Course>,
    pub time_json: String,
    pub is_grey: bool,
}

impl DayData {
    pub fn new(date: NaiveDate, day_of_week: i32, courses: Vec<Course>, time_json: String) -> Self {
        Self {
            date,
            day_of_week,
            courses,
            time_json,
            is_grey: false,
        }
    }

    pub fn is_today(&self, today: NaiveDate) -> bool {
        self.date == today
    }

    pub fn is_tomorrow(&self, today: NaiveDate) -> bool {
        self.date == today + chrono::Duration::days(1)
    }
}

/// WeekData(WidgetContent.kt:174-199)。
#[derive(Debug, Clone, PartialEq)]
pub struct WeekData {
    pub days: Vec<DayData>,
    pub has_table: bool,
    pub is_dark: bool,
    pub theme_key: String,
    pub show_date: bool,
    pub visible_days: Vec<i32>,
    pub semester_status: SemesterStatus,
    pub compact_window: Vec<DayData>,
    pub week_display_status: WeekDisplayStatus,
    pub nearest_busy_target_date: Option<NaiveDate>,
    pub appearance: Option<TodayWidgetAppearance>,
}

impl WeekData {
    pub fn new(days: Vec<DayData>, has_table: bool) -> Self {
        Self {
            days,
            has_table,
            is_dark: false,
            theme_key: KEY_DEFAULT.into(),
            show_date: false,
            visible_days: (1..=7).collect(),
            semester_status: SemesterStatus::InRange,
            compact_window: Vec::new(),
            week_display_status: WeekDisplayStatus::Normal,
            nearest_busy_target_date: None,
            appearance: None,
        }
    }
}

/// TwoDayData(WidgetContent.kt:201-211)。
#[derive(Debug, Clone, PartialEq)]
pub struct TwoDayData {
    pub days: Vec<DayData>,
    pub has_table: bool,
    pub is_dark: bool,
    pub theme_key: String,
    pub semester_status: SemesterStatus,
    pub week_display_status: WeekDisplayStatus,
    pub appearance: Option<TodayWidgetAppearance>,
}

impl TwoDayData {
    pub fn new(days: Vec<DayData>, has_table: bool) -> Self {
        Self {
            days,
            has_table,
            is_dark: false,
            theme_key: KEY_DEFAULT.into(),
            semester_status: SemesterStatus::InRange,
            week_display_status: WeekDisplayStatus::Normal,
            appearance: None,
        }
    }
}
