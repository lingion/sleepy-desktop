//! Sleepy desktop core. Parity baseline: Android v1.1.0 (b356e2349).
//! Module map mirrors the capability map in docs/DESIGN.md.

pub mod backup;
pub mod conflict;
pub mod course_occurrence;
pub mod date_utils;
pub mod db;
pub mod effective_period;
pub mod format;
pub mod holiday_manager;
pub mod holiday_reminder_policy;
pub mod import_text;
pub mod migration;
pub mod model;
pub mod period_deletion;
pub mod prefs;
pub mod share;
pub mod smart_period;
pub mod time_table;
pub mod undo;
pub mod wakeup;

/// Parity baseline commit of the Android source this crate mirrors.
pub const ANDROID_BASELINE: &str = "b356e2349f2faa35fb760a9d76a66e573ba207dc";
